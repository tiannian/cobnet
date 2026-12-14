pub mod config;
pub mod message;
pub mod types;

pub use config::{DnsConfig, UpstreamDnsServer};
pub use message::{QueryRecord, QueryResult, SetRecord, UpdateConfig};
use serviceless::{Service, service};
pub use types::{DnsRecord, RecordClass, RecordType};
mod cache;
mod proxy;
mod storage;
mod upstream;

pub mod error;
pub use error::{DnsError, DnsResult, UpstreamConfigError};

pub struct DnsService {
    config: DnsConfig,
    storage: storage::Storage,
    cache: cache::Cache,
    generation: u64,
    upstream: upstream::Upstream,
}

impl DnsService {
    /// Open the local record database before accepting messages.
    pub async fn new(config: DnsConfig) -> DnsResult<Self> {
        let config = DnsConfig::default().merge(config);
        let storage = storage::Storage::open(config.record_database.clone().unwrap()).await?;
        let mut cache = cache::Cache::default();
        cache.resize(config.cache_size.unwrap());
        let upstream = upstream::Upstream::new(
            config.upstream_dns_servers.as_deref().unwrap_or_default(),
            config.proxy.as_deref(),
        )
        .await?;
        Ok(Self {
            config,
            storage,
            cache,
            generation: 0,
            upstream,
        })
    }
}

#[service(name = "dns")]
impl Service for DnsService {}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_resolver::proto::{
        op::{Message, MessageType},
        rr::{RData, Record, rdata::A},
    };
    use serviceless::{Context, Handler};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, UdpSocket},
    };

    #[tokio::test]
    async fn invalid_database_fails_at_startup() {
        let dir = tempfile::tempdir().unwrap();
        let config = DnsConfig {
            record_database: Some(dir.path().to_owned()),
            ..Default::default()
        };
        assert!(matches!(
            DnsService::new(config).await,
            Err(DnsError::Database(_))
        ));
    }

    #[tokio::test]
    async fn upstream_cache_override_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = tcp.local_addr().unwrap();
        let udp = UdpSocket::bind(addr).await.unwrap();
        let server = tokio::spawn(async move {
            let mut buf = [0; 512];
            let (n, peer) = udp.recv_from(&mut buf).await.unwrap();
            let mut msg = Message::from_vec(&buf[..n]).unwrap();
            msg.metadata.message_type = MessageType::Response;
            msg.metadata.truncation = true;
            udp.send_to(&msg.to_vec().unwrap(), peer).await.unwrap();
            let (mut stream, _) = tcp.accept().await.unwrap();
            let len = stream.read_u16().await.unwrap() as usize;
            stream.read_exact(&mut buf[..len]).await.unwrap();
            let mut msg = Message::from_vec(&buf[..len]).unwrap();
            let name = msg.queries[0].name.clone();
            msg.metadata.message_type = MessageType::Response;
            msg.add_answer(Record::from_rdata(name, 60, RData::A(A::new(192, 0, 2, 1))));
            let data = msg.to_vec().unwrap();
            stream.write_u16(data.len() as u16).await.unwrap();
            stream.write_all(&data).await.unwrap();
        });
        let config = DnsConfig {
            record_database: Some(dir.path().join("dns.redb")),
            upstream_dns_servers: Some(vec![UpstreamDnsServer::Udp(addr)]),
            ..Default::default()
        };
        let mut service = DnsService::new(config.clone()).await.unwrap();
        let mut ctx = Context::new(&service);
        let query = QueryRecord {
            name: "Example.org.".into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        };
        let mut record = service
            .handle(query.clone(), &mut ctx)
            .await
            .unwrap()
            .expect_answer()
            .remove(0);
        assert_eq!(record.data.as_ref(), &[192, 0, 2, 1]);
        server.await.unwrap();
        assert_eq!(
            service
                .handle(query.clone().normalized(), &mut ctx)
                .await
                .unwrap()
                .expect_answer()[0]
                .data,
            record.data
        );
        record.data = bytes::Bytes::from_static(&[192, 0, 2, 2]);
        service
            .handle(
                SetRecord {
                    record: record.clone(),
                },
                &mut ctx,
            )
            .await
            .unwrap();
        assert_eq!(
            service
                .handle(query.clone(), &mut ctx)
                .await
                .unwrap()
                .expect_answer(),
            [record.clone()]
        );
        let bad = DnsConfig {
            record_database: Some(dir.path().to_owned()),
            ..Default::default()
        };
        assert!(matches!(
            service.handle(UpdateConfig { config: bad }, &mut ctx).await,
            Err(DnsError::Database(_))
        ));
        assert_eq!(service.config, config);
        drop(service);
        let mut reopened = DnsService::new(config).await.unwrap();
        let mut ctx = Context::new(&reopened);
        assert_eq!(
            reopened
                .handle(query, &mut ctx)
                .await
                .unwrap()
                .expect_answer(),
            [record]
        );
    }
}
