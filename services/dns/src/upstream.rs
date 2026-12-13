use crate::DnsError;
use crate::{DnsRecord, DnsResult, QueryRecord, RecordClass, RecordType, UpstreamDnsServer};
use hickory_proto::{
    op::{Message, MessageType, Query, ResponseCode},
    rr::Name,
};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore},
};

macro_rules! dns_codes {
    ($ty:ident, $($variant:ident = $code:literal),+) => {
        impl From<$ty> for u16 {
            fn from(value: $ty) -> Self {
                match value { $($ty::$variant => $code,)+ $ty::Unknown(n) => n }
            }
        }
        impl From<u16> for $ty {
            fn from(value: u16) -> Self {
                match value { $($code => Self::$variant,)+ n => Self::Unknown(n) }
            }
        }
    };
}
dns_codes!(RecordClass, IN = 1, CH = 3, HS = 4);
dns_codes!(
    RecordType,
    A = 1,
    AAAA = 28,
    CNAME = 5,
    MX = 15,
    NS = 2,
    PTR = 12,
    SOA = 6,
    SRV = 33,
    TXT = 16,
    CAA = 257,
    HTTPS = 65,
    SVCB = 64,
    DNSKEY = 48,
    DS = 43,
    RRSIG = 46,
    TLSA = 52
);

#[derive(Default)]
pub(crate) struct Upstream {
    http: Option<reqwest::Client>,
    tls: Option<TlsConnector>,
}

impl Upstream {
    pub async fn query(
        &mut self,
        servers: &[UpstreamDnsServer],
        key: &QueryRecord,
    ) -> DnsResult<Vec<DnsRecord>> {
        if servers.is_empty() {
            return Ok(vec![]);
        }
        let mut name = Name::from_ascii(&key.name)?;
        name.set_fqdn(true);
        let mut query = Query::query(name, u16::from(key.record_type).into());
        query.set_query_class(u16::from(key.class).into());
        let mut request = Message::new();
        request.set_recursion_desired(true).add_query(query);
        let mut last = Ok(vec![]);
        for server in servers {
            request.set_id(rand::random());
            last = timeout(Duration::from_secs(5), self.exchange(server, &request))
                .await
                .unwrap_or_else(|e| Err(e.into()));
            if last.is_ok() {
                break;
            }
        }
        last
    }

    async fn exchange(
        &mut self,
        server: &UpstreamDnsServer,
        request: &Message,
    ) -> DnsResult<Vec<DnsRecord>> {
        use UpstreamDnsServer::*;
        let bytes = request.to_vec()?;
        let mut response = match server {
            Udp(addr) => udp(*addr, &bytes).await?,
            Tcp(addr) => framed(TcpStream::connect(addr).await?, &bytes).await?,
            Dot {
                address,
                server_name,
            } => {
                let connector = match &mut self.tls {
                    Some(connector) => connector,
                    slot @ None => {
                        let roots = RootCertStore::from_iter(
                            webpki_roots::TLS_SERVER_ROOTS.iter().cloned(),
                        );
                        // Match reqwest’s ring provider for conventional TLS 1.2 and 1.3.
                        #[allow(deprecated)]
                        let config = ClientConfig::builder_with_provider(Arc::new(
                            tokio_rustls::rustls::crypto::ring::default_provider(),
                        ))
                        .with_safe_default_protocol_versions()?
                        .with_root_certificates(roots)
                        .with_no_client_auth();
                        slot.insert(TlsConnector::from(Arc::new(config)))
                    }
                };
                let stream = connector
                    .connect(
                        server_name.clone().try_into()?,
                        TcpStream::connect(address).await?,
                    )
                    .await?;
                framed(stream, &bytes).await?
            }
            Doh { url } => {
                if self.http.is_none() {
                    self.http = Some(
                        reqwest::Client::builder()
                            .https_only(true)
                            .redirect(reqwest::redirect::Policy::none())
                            .build()?,
                    );
                }
                let mut res = self
                    .http
                    .as_ref()
                    .unwrap()
                    .post(url)
                    .header("Content-Type", "application/dns-message")
                    .header("Accept", "application/dns-message")
                    .body(bytes.clone())
                    .send()
                    .await?
                    .error_for_status()?;
                let mut body = Vec::new();
                while let Some(chunk) = res.chunk().await? {
                    if body.len() + chunk.len() > 65535 {
                        return Err(DnsError::MessageTooLarge);
                    }
                    body.extend_from_slice(&chunk);
                }
                Message::from_vec(&body)?
            }
        };
        if let Udp(addr) = server
            && response.truncated()
            && response.id() == request.id()
        {
            response = framed(TcpStream::connect(addr).await?, &bytes).await?;
        }
        if response.id() != request.id()
            || response.message_type() != MessageType::Response
            || response.op_code() != request.op_code()
            || response.queries() != request.queries()
            || response.truncated()
        {
            return Err(DnsError::InvalidResponse);
        }
        match response.response_code() {
            ResponseCode::NXDomain => return Ok(vec![]),
            ResponseCode::NoError => (),
            code => return Err(DnsError::Upstream(code)),
        }
        Ok(response
            .answers()
            .iter()
            .map(|r| DnsRecord {
                name: r.name().to_ascii(),
                record_type: u16::from(r.record_type()).into(),
                class: u16::from(r.dns_class()).into(),
                ttl: r.ttl(),
                data: r.data().to_string(),
            })
            .collect())
    }
}

async fn udp(addr: SocketAddr, bytes: &[u8]) -> DnsResult<Message> {
    let socket = UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await?;
    socket.connect(addr).await?;
    socket.send(bytes).await?;
    let mut buf = vec![0; 65535];
    let n = socket.recv(&mut buf).await?;
    Ok(Message::from_vec(&buf[..n])?)
}

async fn framed(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    bytes: &[u8],
) -> DnsResult<Message> {
    stream
        .write_u16(u16::try_from(bytes.len()).map_err(|_| DnsError::MessageTooLarge)?)
        .await?;
    stream.write_all(bytes).await?;
    stream.flush().await?;
    let mut buf = vec![0; stream.read_u16().await? as usize];
    stream.read_exact(&mut buf).await?;
    Ok(Message::from_vec(&buf)?)
}
