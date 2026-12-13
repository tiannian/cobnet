use crate::{DnsRecord, DnsService, QueryRecord};
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Add a value to a record set and apply its TTL to the whole set.
#[derive(Message)]
#[message(result = ())]
pub struct SetRecord {
    pub record: DnsRecord,
}

#[async_trait]
impl Handler<SetRecord> for DnsService {
    async fn handle(&mut self, message: SetRecord, _ctx: &mut Context<Self>) {
        let record = message.record;
        let key = QueryRecord {
            name: record.name.clone(),
            record_type: record.record_type.clone(),
            class: record.class.clone(),
        }
        .normalized();
        let records = self.records.entry(key).or_default();
        for existing in records.iter_mut() {
            existing.ttl = record.ttl;
        }
        if !records.iter().any(|existing| existing.data == record.data) {
            records.push(record);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn queries_record_sets_by_name_type_and_class() {
        let service = DnsService::default();
        let (address, run) = Context::new(&service).run(service);
        let task = tokio::spawn(run);
        let query = |record_type: &str, class: &str| QueryRecord {
            name: "Example.org.".into(),
            record_type: record_type.into(),
            class: class.into(),
        };
        let record = |data: &str, ttl| DnsRecord {
            name: "example.org".into(),
            record_type: "A".into(),
            class: "IN".into(),
            ttl,
            data: data.into(),
        };

        for value in [
            record("192.0.2.1", 60),
            record("192.0.2.2", 60),
            record("192.0.2.1", 300),
        ] {
            address.call(SetRecord { record: value }).await.unwrap();
        }
        assert_eq!(
            address.call(query("a", "in")).await.unwrap(),
            vec![record("192.0.2.1", 300), record("192.0.2.2", 300)]
        );
        for other in [query("AAAA", "IN"), query("A", "CH")] {
            assert!(address.call(other).await.unwrap().is_empty());
        }
        address.close_service();
        task.await.unwrap();
    }
}
