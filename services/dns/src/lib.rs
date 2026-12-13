pub mod message;

pub use message::{QueryRecord, SetRecord, UpdateConfig};
use serviceless::{Service, service};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsRecord {
    pub name: String,
    /// DNS type mnemonic, e.g. A, AAAA, MX or TXT.
    pub record_type: String,
    /// DNS class mnemonic, typically IN.
    pub class: String,
    /// Cache lifetime in seconds.
    pub ttl: u32,
    /// RDATA in DNS presentation format, e.g. "10 mail.example.org." for MX.
    pub data: String,
}

#[derive(Default)]
pub struct DnsService {
    records: HashMap<QueryRecord, Vec<DnsRecord>>,
}

#[service(name = "dns")]
impl Service for DnsService {}
