pub mod config;
pub mod message;
pub mod types;

pub use config::{DnsConfig, UpstreamDnsServer};
pub use message::{QueryRecord, SetRecord, UpdateConfig};
use serviceless::{Service, service};
use std::collections::HashMap;
pub use types::{DnsRecord, RecordClass, RecordType};

#[derive(Default)]
pub struct DnsService {
    config: DnsConfig,
    records: HashMap<QueryRecord, Vec<DnsRecord>>,
}

#[service(name = "dns")]
impl Service for DnsService {}
