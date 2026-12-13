pub mod message;
pub mod types;

pub use message::{QueryRecord, SetRecord, UpdateConfig};
use serviceless::{Service, service};
use std::collections::HashMap;
pub use types::{DnsRecord, RecordClass, RecordType};

#[derive(Default)]
pub struct DnsService {
    records: HashMap<QueryRecord, Vec<DnsRecord>>,
}

#[service(name = "dns")]
impl Service for DnsService {}
