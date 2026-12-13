pub mod config;
pub mod message;
pub mod types;

pub use config::{DnsConfig, UpstreamDnsServer};
pub use message::{QueryRecord, SetRecord, UpdateConfig};
use serviceless::{Service, service};
pub use types::{DnsRecord, RecordClass, RecordType};
mod cache;
mod storage;
mod upstream;

pub type DnsError = Box<dyn std::error::Error + Send + Sync>;
type DnsResult<T> = Result<T, DnsError>;

pub struct DnsService {
    config: DnsConfig,
    storage: Option<storage::Storage>,
    cache: cache::Cache,
    upstream: upstream::Upstream,
}

impl Default for DnsService {
    fn default() -> Self {
        let config = DnsConfig::default();
        let mut cache = cache::Cache::default();
        cache.resize(config.cache_size.unwrap());
        Self {
            config,
            storage: None,
            cache,
            upstream: Default::default(),
        }
    }
}

impl DnsService {
    async fn database(&mut self) -> DnsResult<&storage::Storage> {
        if self.storage.is_none() {
            self.storage =
                Some(storage::Storage::open(self.config.record_database.clone().unwrap()).await?);
        }
        Ok(self.storage.as_ref().unwrap())
    }
}

#[service(name = "dns")]
impl Service for DnsService {}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_proto::{
        op::{Message, MessageType},
        rr::{RData, Record, rdata::A},
    };
    use serviceless::{Context, Handler};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, UdpSocket},
    };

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
            msg.set_message_type(MessageType::Response)
                .set_truncated(true);
            udp.send_to(&msg.to_vec().unwrap(), peer).await.unwrap();
            let (mut stream, _) = tcp.accept().await.unwrap();
            let len = stream.read_u16().await.unwrap() as usize;
            stream.read_exact(&mut buf[..len]).await.unwrap();
            let mut msg = Message::from_vec(&buf[..len]).unwrap();
            let name = msg.queries()[0].name().clone();
            msg.set_message_type(MessageType::Response)
                .add_answer(Record::from_rdata(name, 60, RData::A(A::new(192, 0, 2, 1))));
            let data = msg.to_vec().unwrap();
            stream.write_u16(data.len() as u16).await.unwrap();
            stream.write_all(&data).await.unwrap();
        });
        let config = DnsConfig {
            record_database: Some(dir.path().join("dns.redb")),
            upstream_dns_servers: Some(vec![UpstreamDnsServer::Udp(addr)]),
            ..Default::default()
        };
        let mut service = DnsService::default();
        let mut ctx = Context::new(&service);
        service
            .handle(
                UpdateConfig {
                    config: config.clone(),
                },
                &mut ctx,
            )
            .await
            .unwrap();
        let query = QueryRecord {
            name: "Example.org.".into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        };
        let mut record = service
            .handle(query.clone(), &mut ctx)
            .await
            .unwrap()
            .remove(0);
        assert_eq!(record.data, "192.0.2.1");
        server.await.unwrap();
        assert_eq!(
            service
                .handle(query.clone().normalized(), &mut ctx)
                .await
                .unwrap()[0]
                .data,
            record.data
        );
        record.data = "192.0.2.2".into();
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
            service.handle(query.clone(), &mut ctx).await.unwrap(),
            [record.clone()]
        );
        let bad = DnsConfig {
            record_database: Some(dir.path().to_owned()),
            ..Default::default()
        };
        assert!(
            service
                .handle(UpdateConfig { config: bad }, &mut ctx)
                .await
                .is_err()
        );
        assert_eq!(service.config, config);
        drop(service);
        let mut reopened = DnsService::default();
        let mut ctx = Context::new(&reopened);
        reopened
            .handle(UpdateConfig { config }, &mut ctx)
            .await
            .unwrap();
        assert_eq!(reopened.handle(query, &mut ctx).await.unwrap(), [record]);
    }
}
