use crate::DnsResult;
use crate::{DnsRecord, DnsService, RecordClass, RecordType};
use async_trait::async_trait;
use hickory_resolver::proto::{ProtoError, op::Query, rr::Name};
use serviceless::{Context, Handler, Message, ReplyHandle};
use std::time::Instant;

#[derive(serde::Serialize, Clone, Debug, Message, PartialEq, Eq, Hash)]
#[message(result = DnsResult<QueryResult>)]
pub struct QueryRecord {
    pub name: String,
    pub record_type: RecordType,
    pub class: RecordClass,
}

/// DNS outcomes are distinct from transport and storage failures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryResult {
    Answer(Vec<DnsRecord>),
    /// NOERROR with no matching records.
    NoData,
    /// The upstream explicitly reported that the name does not exist.
    NxDomain,
}

impl QueryResult {
    #[cfg(test)]
    pub(crate) fn expect_answer(self) -> Vec<DnsRecord> {
        match self {
            Self::Answer(records) => records,
            other => panic!("expected DNS records, got {other:?}"),
        }
    }
}

impl TryFrom<&QueryRecord> for Query {
    type Error = ProtoError;

    fn try_from(key: &QueryRecord) -> Result<Self, Self::Error> {
        let mut name = Name::from_ascii(&key.name)?;
        name.set_fqdn(true);
        let mut query = Query::query(name, u16::from(key.record_type).into());
        query.set_query_class(u16::from(key.class).into());
        Ok(query)
    }
}

impl QueryRecord {
    pub(crate) fn normalized(mut self) -> Self {
        if self.name.ends_with('.') && self.name != "." {
            self.name.pop();
        }
        self.name.make_ascii_lowercase();
        self
    }
}

// Bound concurrent lookups and their sockets. At capacity, process one
// request inline to apply mailbox backpressure without dropping requests.
const MAX_BACKGROUND_QUERIES: usize = 128;

struct Answer {
    result: QueryResult,
    fetched: Instant,
}

impl DnsService {
    fn lookup(&self, key: QueryRecord) -> impl Future<Output = DnsResult<Answer>> + Send + 'static {
        let storage = self.storage.clone();
        let upstream = self.upstream.clone();
        async move {
            let local = storage.get(&key).await?;
            drop(storage);
            let result = match local {
                Some(records) => QueryResult::Answer(records),
                None => upstream.query(&key).await?,
            };
            Ok(Answer {
                result,
                fetched: Instant::now(),
            })
        }
    }

    fn finish_query(
        &mut self,
        key: QueryRecord,
        generation: u64,
        answer: DnsResult<Answer>,
    ) -> DnsResult<QueryResult> {
        let Answer { result, fetched } = answer?;
        // A local write or configuration change may have invalidated the cache
        // while this lookup was in flight.
        if generation == self.generation
            && let QueryResult::Answer(records) = &result
        {
            self.cache.put(key, records, fetched);
        }
        Ok(result)
    }
}

#[async_trait]
impl Handler<QueryRecord> for DnsService {
    async fn handle(
        &mut self,
        message: QueryRecord,
        _ctx: &mut Context<Self>,
    ) -> DnsResult<QueryResult> {
        let key = message.normalized();
        if let Some(records) = self.cache.get(&key, Instant::now()) {
            return Ok(QueryResult::Answer(records));
        }
        let result = self.lookup(key.clone()).await;
        self.finish_query(key, self.generation, result)
    }

    async fn handle_preferred(
        &mut self,
        message: QueryRecord,
        ctx: &mut Context<Self>,
        reply: ReplyHandle<QueryRecord>,
    ) {
        if reply.is_closed() {
            return;
        }
        if ctx.pending_tasks() >= MAX_BACKGROUND_QUERIES {
            let _ = reply.send(self.handle(message, ctx).await);
            return;
        }
        let key = message.normalized();
        if let Some(records) = self.cache.get(&key, Instant::now()) {
            let _ = reply.send(Ok(QueryResult::Answer(records)));
            return;
        }
        let generation = self.generation;
        ctx.spawn_with_commit(self.lookup(key.clone()), move |service, _, result| {
            Box::pin(async move {
                let result = service.finish_query(key, generation, result);
                let _ = reply.send(result);
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DnsConfig, UpdateConfig, UpstreamDnsServer};
    use hickory_resolver::proto::{
        op::{Message as Packet, MessageType},
        rr::{RData, Record, rdata::A},
    };
    use tokio::{
        net::UdpSocket,
        time::{Duration, timeout},
    };

    #[tokio::test]
    async fn local_records_are_cached_until_set_invalidates_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = DnsService::new(DnsConfig {
            record_database: Some(dir.path().join("dns.redb")),
            ..Default::default()
        })
        .await
        .unwrap();
        let mut ctx = Context::new(&service);
        let key = QueryRecord {
            name: "local.example".into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        };
        let record = move |last| DnsRecord {
            name: "LOCAL.example.".into(),
            class: key.class,
            record_type: key.record_type,
            ttl: 600,
            data: vec![192, 0, 2, last].into(),
        };
        service.storage.set(&key, record(1)).await.unwrap();
        let first = service
            .handle(key.clone(), &mut ctx)
            .await
            .unwrap()
            .expect_answer();
        assert_eq!(first, [record(1)]);
        // Bypass SetRecord to distinguish a cache hit from a second redb read.
        service.storage.set(&key, record(2)).await.unwrap();
        let cached = service
            .handle(key.clone(), &mut ctx)
            .await
            .unwrap()
            .expect_answer();
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0].data, first[0].data);
        let generation = service.generation;
        let pending = service.lookup(key.clone()).await;
        service
            .handle(crate::SetRecord { record: record(3) }, &mut ctx)
            .await
            .unwrap();
        service
            .finish_query(key.clone(), generation, pending)
            .unwrap();
        assert!(service.cache.get(&key, Instant::now()).is_none());
        assert_eq!(
            service.handle(key, &mut ctx).await.unwrap().expect_answer(),
            [record(1), record(2), record(3)]
        );
    }

    async fn receive(socket: &UdpSocket, last: u8) -> (Vec<u8>, std::net::SocketAddr) {
        let mut buf = [0; 512];
        let (n, peer) = socket.recv_from(&mut buf).await.unwrap();
        let mut packet = Packet::from_vec(&buf[..n]).unwrap();
        let name = packet.queries[0].name.clone();
        packet.metadata.message_type = MessageType::Response;
        packet.add_answer(Record::from_rdata(
            name,
            60,
            RData::A(A::new(192, 0, 2, last)),
        ));
        (packet.to_vec().unwrap(), peer)
    }

    #[tokio::test]
    async fn replies_out_of_order_and_discards_stale_cache_writes() {
        let dir = tempfile::tempdir().unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let service = DnsService::new(DnsConfig {
            record_database: Some(dir.path().join("dns.redb")),
            upstream_dns_servers: Some(vec![UpstreamDnsServer::Udp(socket.local_addr().unwrap())]),
            ..Default::default()
        })
        .await
        .unwrap();
        let (addr, run) = Context::new(&service).run(service);
        let task = tokio::spawn(run);
        let query = |name: &str| QueryRecord {
            name: name.into(),
            class: RecordClass::IN,
            record_type: RecordType::A,
        };
        timeout(Duration::from_secs(3), async {
            let slow = addr.call(query("slow.example"));
            tokio::pin!(slow);
            let (late, peer) = tokio::select! {
                packet = receive(&socket,1) => packet,
                result = &mut slow => panic!("premature reply: {result:?}"),
            };
            let (fast, ()) = tokio::join!(addr.call(query("fast.example")), async {
                let (packet, other) = receive(&socket, 2).await;
                assert_ne!(peer, other);
                socket.send_to(&packet, other).await.unwrap();
            });
            let records = fast.unwrap().unwrap().expect_answer();
            assert_eq!(records[0].data.as_ref(), &[192, 0, 2, 2]);
            assert_eq!(
                addr.call(query("FAST.example."))
                    .await
                    .unwrap()
                    .unwrap()
                    .expect_answer()[0]
                    .data,
                records[0].data
            );
            addr.call(UpdateConfig {
                config: DnsConfig {
                    record_database: None,
                    cache_size: None,
                    proxy: None,
                    upstream_dns_servers: Some(vec![]),
                },
            })
            .await
            .unwrap()
            .unwrap();
            socket.send_to(&late, peer).await.unwrap();
            assert_eq!(
                slow.await.unwrap().unwrap().expect_answer()[0]
                    .data
                    .as_ref(),
                &[192, 0, 2, 1]
            );
            assert_eq!(
                addr.call(query("slow.example")).await.unwrap().unwrap(),
                QueryResult::NoData
            );
        })
        .await
        .unwrap();
        addr.close_service();
        task.await.unwrap();
    }
}
