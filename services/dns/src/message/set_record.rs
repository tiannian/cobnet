use crate::DnsResult;
use crate::{DnsRecord, DnsService, QueryRecord};
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Add a value to a record set and apply its TTL to the whole set.
#[derive(Message)]
#[message(result = DnsResult<()>)]
pub struct SetRecord {
    pub record: DnsRecord,
}

#[async_trait]
impl Handler<SetRecord> for DnsService {
    async fn handle(&mut self, message: SetRecord, _ctx: &mut Context<Self>) -> DnsResult<()> {
        let record = message.record;
        let key = QueryRecord {
            name: record.name.clone(),
            record_type: record.record_type,
            class: record.class,
        }
        .normalized();
        self.storage.set(&key, record).await?;
        self.generation = self.generation.wrapping_add(1);
        self.cache.remove(&key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};

    #[tokio::test]
    async fn queries_record_sets_by_name_type_and_class() {
        let dir = tempfile::tempdir().unwrap();
        let service = DnsService::new(crate::DnsConfig {
            record_database: Some(dir.path().join("records.redb")),
            ..Default::default()
        })
        .await
        .unwrap();
        let (address, run) = Context::new(&service).run(service);
        let task = tokio::spawn(run);
        let query = |record_type, class| QueryRecord {
            name: "Example.org.".into(),
            record_type,
            class,
        };
        let record = |last: u8, ttl| DnsRecord {
            name: "example.org".into(),
            record_type: RecordType::A,
            class: RecordClass::IN,
            ttl,
            data: bytes::Bytes::from(vec![192, 0, 2, last]),
        };

        for value in [record(1, 60), record(2, 60), record(1, 300)] {
            address
                .call(SetRecord { record: value })
                .await
                .unwrap()
                .unwrap();
        }
        assert_eq!(
            address
                .call(query(RecordType::A, RecordClass::IN))
                .await
                .unwrap()
                .unwrap()
                .expect_answer(),
            vec![record(1, 300), record(2, 300)]
        );
        for other in [
            query(RecordType::AAAA, RecordClass::IN),
            query(RecordType::A, RecordClass::CH),
        ] {
            assert_eq!(
                address.call(other).await.unwrap().unwrap(),
                crate::QueryResult::NoData
            );
        }
        address.close_service();
        task.await.unwrap();
    }
}
