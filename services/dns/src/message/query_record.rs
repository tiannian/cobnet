use crate::DnsResult;
use crate::{DnsRecord, DnsService, RecordClass, RecordType};
use async_trait::async_trait;
use hickory_proto::{ProtoError, op::Query, rr::Name};
use serviceless::{Context, Handler, Message};

#[derive(serde::Serialize, Clone, Debug, Message, PartialEq, Eq, Hash)]
#[message(result = DnsResult<Vec<DnsRecord>>)]
pub struct QueryRecord {
    pub name: String,
    pub record_type: RecordType,
    pub class: RecordClass,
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

#[async_trait]
impl Handler<QueryRecord> for DnsService {
    async fn handle(
        &mut self,
        message: QueryRecord,
        _ctx: &mut Context<Self>,
    ) -> DnsResult<Vec<DnsRecord>> {
        let key = message.normalized();
        if let Some(records) = self.storage.get(&key).await? {
            return Ok(records);
        }
        if let Some(records) = self.cache.get(&key, std::time::Instant::now()) {
            return Ok(records);
        }
        let servers = self
            .config
            .upstream_dns_servers
            .as_deref()
            .unwrap_or_default();
        let records = self.upstream.query(servers, &key).await?;
        self.cache.put(key, &records, std::time::Instant::now());
        Ok(records)
    }
}
