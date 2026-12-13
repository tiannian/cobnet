use crate::DnsError;
use crate::{DnsRecord, DnsResult, QueryRecord, UpstreamDnsServer};
use hickory_proto::op::{Message, MessageType, Query, ResponseCode};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, pki_types::ServerName},
};

const PRECONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const QUERY_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct Upstream {
    clients: Vec<UpstreamClient>,
}

// One idle connection per transport. Concurrent queries take exclusive ownership
// or open another connection. No lock is held during network I/O.
enum UpstreamClient {
    Udp {
        socket: Mutex<Option<UdpSocket>>,
        fallback: StreamClient,
    },

    Tcp(StreamClient),

    Dot(StreamClient),

    Doh {
        url: String,
        client: reqwest::Client,
    },
}

impl Upstream {
    pub async fn new(servers: &[UpstreamDnsServer]) -> DnsResult<Self> {
        // Poll all connection attempts concurrently, preserving failover order.
        let clients =
            futures_util::future::try_join_all(servers.iter().map(UpstreamClient::new)).await?;
        Ok(Self { clients })
    }

    pub async fn query(&self, key: &QueryRecord) -> DnsResult<Vec<DnsRecord>> {
        if self.clients.is_empty() {
            return Ok(vec![]);
        }
        let mut request = Message::new();
        request
            .set_recursion_desired(true)
            .add_query(Query::try_from(key)?);
        let mut last = Ok(vec![]);
        for client in &self.clients {
            request.set_id(rand::random());
            last = timeout(QUERY_TIMEOUT, client.exchange(&request))
                .await
                .unwrap_or_else(|e| Err(e.into()));
            if last.is_ok() {
                break;
            }
        }
        last
    }
}

impl UpstreamClient {
    async fn new(server: &UpstreamDnsServer) -> DnsResult<Self> {
        Ok(match server {
            UpstreamDnsServer::Udp(address) => Self::Udp {
                socket: Mutex::new(open_udp(*address).await.ok()),
                fallback: StreamClient::tcp(*address),
            },
            UpstreamDnsServer::Tcp(address) => {
                Self::Tcp(StreamClient::tcp(*address).preconnect().await)
            }
            UpstreamDnsServer::Dot {
                address,
                server_name,
            } => {
                let tls = TlsConnector::from(Arc::new(tls_config()?));
                let mut client = StreamClient::tcp(*address);
                client.tls = Some((tls, server_name.clone().try_into()?));
                Self::Dot(client.preconnect().await)
            }
            UpstreamDnsServer::Doh { url } => Self::Doh {
                url: url.clone(),
                client: doh_client()?,
            },
        })
    }

    async fn exchange(&self, request: &Message) -> DnsResult<Vec<DnsRecord>> {
        let bytes = request.to_vec()?;
        let response = match self {
            Self::Udp { socket, fallback } => {
                let response = udp(socket, fallback.address, request, &bytes).await?;
                if response.truncated() {
                    fallback.exchange(request, &bytes).await?
                } else {
                    response
                }
            }
            Self::Tcp(client) | Self::Dot(client) => client.exchange(request, &bytes).await?,
            Self::Doh { url, client } => doh(client, url, bytes).await?,
        };
        if !matches_request(request, &response) || response.truncated() {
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
            .map(DnsRecord::try_from)
            .collect::<Result<_, _>>()?)
    }
}

async fn doh(client: &reqwest::Client, url: &str, bytes: Vec<u8>) -> DnsResult<Message> {
    let mut res = client
        .post(url)
        .header("Content-Type", "application/dns-message")
        .header("Accept", "application/dns-message")
        .body(bytes)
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
    Ok(Message::from_vec(&body)?)
}

trait DnsStream: AsyncRead + AsyncWrite + Unpin + Send + Sync {}
impl DnsStream for TcpStream {}
impl DnsStream for tokio_rustls::client::TlsStream<TcpStream> {}

struct StreamClient {
    address: SocketAddr,
    tls: Option<(TlsConnector, ServerName<'static>)>,
    stream: Mutex<Option<Box<dyn DnsStream>>>,
}

impl StreamClient {
    fn tcp(address: SocketAddr) -> Self {
        Self {
            address,
            tls: None,
            stream: Mutex::default(),
        }
    }

    async fn connect(&self) -> DnsResult<Box<dyn DnsStream>> {
        let tcp = TcpStream::connect(self.address).await?;
        if let Some((connector, name)) = &self.tls {
            return Ok(Box::new(connector.connect(name.clone(), tcp).await?));
        }
        Ok(Box::new(tcp))
    }

    async fn preconnect(self) -> Self {
        // An unavailable upstream must not prevent local DNS service startup.
        if let Ok(Ok(stream)) = timeout(PRECONNECT_TIMEOUT, self.connect()).await {
            *self.stream.lock().unwrap() = Some(stream);
        }
        self
    }

    async fn exchange(&self, request: &Message, bytes: &[u8]) -> DnsResult<Message> {
        // Keep the stream out of the client while a frame is in flight. On
        // cancellation a partially read or written stream must be dropped.
        let mut retried = false;
        loop {
            let idle = self.stream.lock().unwrap().take();
            let mut stream = match idle {
                Some(stream) => stream,
                None => self.connect().await?,
            };
            match framed(&mut stream, bytes).await {
                Err(DnsError::Io(_)) if !retried => retried = true,
                Err(err) => return Err(err),
                Ok(response) => {
                    if !matches_request(request, &response) || response.truncated() {
                        return Err(DnsError::InvalidResponse);
                    }
                    *self.stream.lock().unwrap() = Some(stream);
                    return Ok(response);
                }
            }
        }
    }
}

async fn open_udp(addr: SocketAddr) -> DnsResult<UdpSocket> {
    let socket = UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await?;
    socket.connect(addr).await?;
    Ok(socket)
}

async fn udp(
    slot: &Mutex<Option<UdpSocket>>,
    addr: SocketAddr,
    request: &Message,
    bytes: &[u8],
) -> DnsResult<Message> {
    let idle = slot.lock().unwrap().take();
    let socket = match idle {
        Some(socket) => socket,
        None => open_udp(addr).await?,
    };
    socket.send(bytes).await?;
    let mut buf = vec![0; 65535];
    loop {
        let n = socket.recv(&mut buf).await?;
        if let Ok(response) = Message::from_vec(&buf[..n])
            && matches_request(request, &response)
        {
            *slot.lock().unwrap() = Some(socket);
            return Ok(response);
        }
    }
}

fn tls_config() -> DnsResult<ClientConfig> {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = tokio_rustls::rustls::crypto::aws_lc_rs::default_provider();
    Ok(ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn doh_client() -> DnsResult<reqwest::Client> {
    let mut tls = tls_config()?;
    // reqwest leaves ALPN negotiation to the supplied rustls configuration.
    tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(reqwest::Client::builder()
        .use_preconfigured_tls(tls)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}

fn matches_request(request: &Message, response: &Message) -> bool {
    response.id() == request.id()
        && response.message_type() == MessageType::Response
        && response.op_code() == request.op_code()
        && response.queries() == request.queries()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};

    #[tokio::test]
    async fn builds_encrypted_dns_clients() {
        let config = tls_config().unwrap();
        assert!(config.alpn_protocols.is_empty());
        let _connector = TlsConnector::from(Arc::new(config));
        doh_client().unwrap();
    }

    #[tokio::test]
    async fn reuses_udp_socket_and_ignores_unrelated_replies() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = server.local_addr().unwrap();
        let upstream = Upstream::new(&[UpstreamDnsServer::Udp(addr)])
            .await
            .unwrap();
        let mut buf = [0; 512];
        let UpstreamClient::Udp { socket, .. } = &upstream.clients[0] else {
            panic!("missing initial UDP socket")
        };
        let peer = socket
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .local_addr()
            .unwrap();
        for name in ["first.example.", "second.example."] {
            let key = QueryRecord {
                name: name.into(),
                class: RecordClass::IN,
                record_type: RecordType::A,
            };

            let reply = async {
                let (n, client) = server.recv_from(&mut buf).await.unwrap();
                assert_eq!(peer, client);
                let mut msg = Message::from_vec(&buf[..n]).unwrap();
                msg.set_message_type(MessageType::Response);
                let mut wrong = msg.clone();
                wrong
                    .set_id(msg.id().wrapping_add(1))
                    .set_response_code(ResponseCode::ServFail);
                server
                    .send_to(&wrong.to_vec().unwrap(), client)
                    .await
                    .unwrap();
                wrong.set_id(msg.id()).add_query(Query::new());
                server
                    .send_to(&wrong.to_vec().unwrap(), client)
                    .await
                    .unwrap();
                server
                    .send_to(&msg.to_vec().unwrap(), client)
                    .await
                    .unwrap();
            };
            let (result, ()) = tokio::join!(upstream.query(&key), async {
                timeout(Duration::from_secs(2), reply).await.unwrap()
            });
            assert!(result.unwrap().is_empty());
        }
        let key = test_key();
        let cancel_after_send = async {
            tokio::select! {
                result = upstream.query(&key) => panic!("unexpected reply: {result:?}"),
                packet = server.recv_from(&mut buf) => assert_eq!(packet.unwrap().1, peer),
            }
        };
        timeout(Duration::from_secs(2), cancel_after_send)
            .await
            .unwrap();
        assert!(socket.lock().unwrap().is_none());
    }

    fn test_key() -> QueryRecord {
        QueryRecord {
            name: "test.example".into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        }
    }

    async fn answer(stream: &mut TcpStream) {
        let mut buf = vec![0; stream.read_u16().await.unwrap() as usize];
        stream.read_exact(&mut buf).await.unwrap();
        let mut msg = Message::from_vec(&buf).unwrap();
        msg.set_message_type(MessageType::Response);
        let data = msg.to_vec().unwrap();
        stream.write_u16(data.len() as u16).await.unwrap();
        stream.write_all(&data).await.unwrap();
    }

    #[tokio::test]
    async fn tcp_preconnect_reuse_and_reconnect() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = UpstreamDnsServer::Tcp(listener.local_addr().unwrap());
        let upstream = Upstream::new(&[server]).await.unwrap();
        let (mut stream, _) = timeout(PRECONNECT_TIMEOUT, listener.accept())
            .await
            .unwrap()
            .unwrap();
        let key = test_key();
        for _ in 0..2 {
            let (result, ()) = tokio::join!(upstream.query(&key), answer(&mut stream));
            result.unwrap();
        }
        drop(stream);
        let reconnect = async {
            let (mut stream, _) = listener.accept().await.unwrap();
            answer(&mut stream).await;
        };
        let (result, ()) = timeout(QUERY_TIMEOUT, async {
            tokio::join!(upstream.query(&key), reconnect)
        })
        .await
        .unwrap();
        result.unwrap();
    }

    #[tokio::test]
    async fn stalled_tls_handshake_does_not_block_tcp_preconnect() {
        use tokio::net::TcpListener;
        let dot = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let servers = [
            UpstreamDnsServer::Dot {
                address: dot.local_addr().unwrap(),
                server_name: "dns.example".into(),
            },
            UpstreamDnsServer::Tcp(tcp.local_addr().unwrap()),
        ];
        let peers = async {
            let (mut tls, _) = dot.accept().await.unwrap();
            // Hold the TLS handshake open while the next server connects.
            assert_eq!(tls.read_u8().await.unwrap(), 22);
            let (plain, _) = tcp.accept().await.unwrap();
            (tls, plain)
        };
        let (upstream, accepted) =
            tokio::join!(Upstream::new(&servers), timeout(PRECONNECT_TIMEOUT, peers));
        let _peers = accepted.unwrap();
        let upstream = upstream.unwrap();
        assert!(
            matches!(&upstream.clients[..], [UpstreamClient::Dot(dot), UpstreamClient::Tcp(tcp)] if dot.stream.lock().unwrap().is_none() && tcp.stream.lock().unwrap().is_some())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn timeout_drops_partial_frame_and_fails_over() {
        let first = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let second = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream = Upstream::new(&[
            UpstreamDnsServer::Tcp(first.local_addr().unwrap()),
            UpstreamDnsServer::Tcp(second.local_addr().unwrap()),
        ])
        .await
        .unwrap();
        let (mut stalled, _) = first.accept().await.unwrap();
        let (mut backup, _) = second.accept().await.unwrap();
        stalled.write_u16(128).await.unwrap();
        let key = test_key();
        let (result, ()) = timeout(QUERY_TIMEOUT * 3, async {
            tokio::join!(upstream.query(&key), answer(&mut backup))
        })
        .await
        .unwrap();
        result.unwrap();
        assert!(
            matches!(&upstream.clients[0],UpstreamClient::Tcp(client) if client.stream.lock().unwrap().is_none())
        );
    }
}
