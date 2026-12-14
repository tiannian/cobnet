use crate::proxy::{Provider, Proxy};
use crate::{
    DnsError, DnsRecord, DnsResult, QueryRecord, QueryResult, UpstreamConfigError,
    UpstreamDnsServer,
};
use futures_util::StreamExt;
use hickory_resolver::{
    NameServer, NameServerPool, PoolContext, TlsConfig,
    config::{NameServerConfig, ResolverOpts, ServerOrderingStrategy},
    net::xfer::DnsHandle,
    proto::op::{DnsRequestOptions, Query, ResponseCode},
};
use std::sync::Arc;

// Use the transport pool directly so DnsService owns the only answer cache.
#[derive(Clone)]
pub(crate) struct Upstream {
    pool: Option<NameServerPool<Provider>>,
}

impl Upstream {
    pub async fn new(servers: &[UpstreamDnsServer], proxy: Option<&str>) -> DnsResult<Self> {
        let proxy = proxy.map(str::parse::<Proxy>).transpose()?;
        if servers.is_empty() {
            return Ok(Self { pool: None });
        }
        let mut configs = Vec::new();
        for server in servers {
            let mut provider = Provider::default();
            let (mut config, port) = match server {
                UpstreamDnsServer::Udp(addr) => {
                    (NameServerConfig::udp_and_tcp(addr.ip()), addr.port())
                }
                UpstreamDnsServer::Tcp(addr) => (NameServerConfig::tcp(addr.ip()), addr.port()),
                UpstreamDnsServer::Dot {
                    address,
                    server_name,
                } => {
                    // Preserve the configured DoT IP; server_name is used for TLS only.
                    if let Some(proxy) = &proxy {
                        provider = Provider::new(proxy.clone(), address.ip().to_string());
                    }
                    (
                        NameServerConfig::tls(address.ip(), server_name.as_str().into()),
                        address.port(),
                    )
                }
                UpstreamDnsServer::Doh { url } => {
                    configs.extend(https_servers(url, proxy.as_ref()).await?);
                    continue;
                }
            };
            for connection in &mut config.connections {
                connection.port = port;
            }
            configs.push((config, provider));
        }
        let mut options = ResolverOpts::default();
        options.server_ordering_strategy = ServerOrderingStrategy::UserProvidedOrder;
        options.num_concurrent_reqs = 1;
        let servers = configs
            .into_iter()
            .map(|(config, provider)| Arc::new(NameServer::new([], config, &options, provider)))
            .collect();
        let context = Arc::new(PoolContext::new(options, TlsConfig::new()?));
        let pool = NameServerPool::from_nameservers(servers, context);
        Ok(Self { pool: Some(pool) })
    }

    pub async fn query(&self, key: &QueryRecord) -> DnsResult<QueryResult> {
        let Some(pool) = &self.pool else {
            return Ok(QueryResult::NoData);
        };
        let mut replies = pool.lookup(Query::try_from(key)?, DnsRequestOptions::default());
        match replies.next().await.ok_or(DnsError::MissingResponse)? {
            Ok(reply) if reply.response_code == ResponseCode::NXDomain => Ok(QueryResult::NxDomain),
            Ok(reply) if reply.answers.is_empty() => Ok(QueryResult::NoData),
            Ok(reply) => Ok(QueryResult::Answer(
                reply
                    .answers
                    .iter()
                    .map(DnsRecord::try_from)
                    .collect::<Result<_, _>>()?,
            )),
            Err(error) if error.is_nx_domain() => Ok(QueryResult::NxDomain),
            Err(error) if error.is_no_records_found() => Ok(QueryResult::NoData),
            Err(error) => Err(error.into()),
        }
    }
}

async fn https_servers(
    url: &str,
    proxy: Option<&Proxy>,
) -> DnsResult<Vec<(NameServerConfig, Provider)>> {
    let uri = url.parse::<http::Uri>().map_err(UpstreamConfigError::Uri)?;
    let host = uri
        .host()
        .filter(|_| uri.scheme_str() == Some("https"))
        .ok_or(UpstreamConfigError::InvalidHttpsEndpoint)?;
    let host = host.trim_matches(['[', ']']);
    let port = uri.port_u16().unwrap_or(443);
    let path = uri.path_and_query().map(|p| Arc::<str>::from(p.as_str()));
    let route = match proxy {
        Some(proxy) => proxy.clone(),
        None => Proxy::for_https(host, port)?,
    };
    let config = |ip| {
        let mut config = NameServerConfig::https(ip, host.into(), path.clone());
        config.connections[0].port = port;
        config
    };
    if !matches!(route, Proxy::Direct) {
        // Hickory requires an IP even when the proxy resolves the name.
        // The tunnel provider only uses the port and never dials this placeholder.
        let ip = host
            .parse()
            .unwrap_or(std::net::Ipv4Addr::UNSPECIFIED.into());
        return Ok(vec![(config(ip), Provider::new(route, host.into()))]);
    }
    let configs: Vec<_> = tokio::net::lookup_host((host, port))
        .await?
        .map(|addr| (config(addr.ip()), Provider::default()))
        .collect();
    if configs.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("no address for DoH host {host}"),
        )
        .into());
    }
    Ok(configs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};
    use hickory_resolver::{
        config::ProtocolConfig,
        proto::{
            op::Message,
            rr::{RData, Record, rdata::A},
        },
    };
    use tokio::{
        net::UdpSocket,
        time::{Duration, timeout},
    };

    fn key() -> QueryRecord {
        QueryRecord {
            name: "example.org".into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        }
    }

    async fn reply(socket: &UdpSocket, code: ResponseCode, last: Option<u8>) {
        let mut buf = [0; 2048];
        let (n, peer) = socket.recv_from(&mut buf).await.unwrap();
        let mut response = Message::from_vec(&buf[..n]).unwrap().into_response();
        response.metadata.response_code = code;
        if let Some(last) = last {
            response.add_answer(Record::from_rdata(
                response.queries[0].name.clone(),
                60,
                RData::A(A::new(192, 0, 2, last)),
            ));
        }
        socket
            .send_to(&response.to_vec().unwrap(), peer)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn reuses_tcp_and_reconnects_after_close() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream = Upstream::new(
            &[UpstreamDnsServer::Tcp(listener.local_addr().unwrap())],
            Some("http://127.0.0.1:1"),
        )
        .await
        .unwrap();
        let server = async {
            for count in [2, 1] {
                let (mut stream, _) = listener.accept().await.unwrap();
                for _ in 0..count {
                    let mut buf = vec![0; stream.read_u16().await.unwrap() as usize];
                    stream.read_exact(&mut buf).await.unwrap();
                    let response = Message::from_vec(&buf)
                        .unwrap()
                        .into_response()
                        .to_vec()
                        .unwrap();
                    stream.write_u16(response.len() as u16).await.unwrap();
                    stream.write_all(&response).await.unwrap();
                }
            }
        };
        let client = async {
            for _ in 0..3 {
                assert_eq!(upstream.query(&key()).await.unwrap(), QueryResult::NoData);
            }
        };
        timeout(Duration::from_secs(4), async {
            tokio::join!(server, client)
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn fails_over_in_order_on_servfail() {
        let first = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let second = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let upstream = Upstream::new(
            &[
                UpstreamDnsServer::Udp(first.local_addr().unwrap()),
                UpstreamDnsServer::Udp(second.local_addr().unwrap()),
            ],
            None,
        )
        .await
        .unwrap();
        timeout(Duration::from_secs(3), async {
            let query = key();
            let (result, ()) = tokio::join!(upstream.query(&query), async {
                reply(&first, ResponseCode::ServFail, None).await;
                reply(&second, ResponseCode::NoError, Some(2)).await;
            });
            assert_eq!(
                result.unwrap().expect_answer()[0].data.as_ref(),
                &[192, 0, 2, 2]
            );
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn pool_does_not_cache_positive_or_negative_answers() {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let upstream = Upstream::new(
            &[UpstreamDnsServer::Udp(socket.local_addr().unwrap())],
            None,
        )
        .await
        .unwrap();
        let query = key();
        timeout(Duration::from_secs(3), async {
            for (code, last) in [
                (ResponseCode::NoError, Some(1)),
                (ResponseCode::NXDomain, None),
                (ResponseCode::NoError, None),
                (ResponseCode::NoError, Some(2)),
            ] {
                let (result, ()) = tokio::join!(upstream.query(&query), reply(&socket, code, last));
                let result = result.unwrap();
                if let Some(last) = last {
                    assert_eq!(result.expect_answer()[0].data[3], last);
                } else if code == ResponseCode::NXDomain {
                    assert_eq!(result, QueryResult::NxDomain);
                } else {
                    assert_eq!(result, QueryResult::NoData);
                }
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn preserves_https_endpoint() {
        let configs = https_servers("https://[::1]:8443/custom?key=value", Some(&Proxy::Direct))
            .await
            .unwrap();
        let connection = &configs[0].0.connections[0];
        assert_eq!(connection.port, 8443);
        assert!(
            matches!(&connection.protocol,ProtocolConfig::Https{server_name,path} if &**server_name=="::1" && &**path=="/custom?key=value")
        );
    }

    #[tokio::test]
    async fn tunnels_before_tls_and_preserves_upstream_targets() {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        for (scheme, endpoint) in [
            ("http", "tls://192.0.2.1:853#dns.example"),
            ("socks5", "https://dns.invalid:8443/custom"),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let proxy = format!("{scheme}://{}", listener.local_addr().unwrap());
            let upstream = Upstream::new(&[endpoint.parse().unwrap()], Some(&proxy))
                .await
                .unwrap();
            let handshake = async {
                let (socket, _) = listener.accept().await.unwrap();
                let mut stream = BufReader::new(socket);
                if scheme == "http" {
                    let mut line = String::new();
                    stream.read_line(&mut line).await.unwrap();
                    assert_eq!(line, "CONNECT 192.0.2.1:853 HTTP/1.1\r\n");
                    loop {
                        line.clear();
                        assert!(stream.read_line(&mut line).await.unwrap() > 0);
                        if line == "\r\n" {
                            break;
                        }
                    }
                    stream
                        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                        .await
                        .unwrap();
                } else {
                    let mut greeting = [0; 3];
                    stream.read_exact(&mut greeting).await.unwrap();
                    assert_eq!(greeting, [5, 1, 0]);
                    stream.write_all(&[5, 0]).await.unwrap();
                    let mut request = [0; 18];
                    stream.read_exact(&mut request).await.unwrap();
                    assert_eq!(&request[..5], &[5, 1, 0, 3, 11]);
                    assert_eq!(&request[5..16], b"dns.invalid");
                    assert_eq!(&request[16..], &8443u16.to_be_bytes());
                    stream
                        .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1])
                        .await
                        .unwrap();
                }
                // The first tunneled bytes must be a TLS handshake record.
                assert_eq!(stream.read_u16().await.unwrap(), 0x1603);
            };
            let query = key();
            tokio::select! {
                biased;
                result = timeout(Duration::from_secs(3), handshake) => result.unwrap(),
                result = upstream.query(&query) => panic!("query ended before TLS: {result:?}"),
            }
        }
    }
}
