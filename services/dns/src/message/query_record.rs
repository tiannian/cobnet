use crate::{DnsRecord, DnsService};
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Message, PartialEq, Eq, Hash)]
#[message(result = Vec<DnsRecord>)]
pub struct QueryRecord {
    pub name: String,
    pub record_type: String,
    pub class: String,
}

impl QueryRecord {
    pub(crate) fn normalized(mut self) -> Self {
        if self.name.ends_with('.') && self.name != "." {
            self.name.pop();
        }
        self.name.make_ascii_lowercase();
        self.record_type.make_ascii_uppercase();
        self.class.make_ascii_uppercase();
        self
    }
}

#[async_trait]
impl Handler<QueryRecord> for DnsService {
    async fn handle(&mut self, message: QueryRecord, _ctx: &mut Context<Self>) -> Vec<DnsRecord> {
        self.records
            .get(&message.normalized())
            .cloned()
            .unwrap_or_default()
    }
}
