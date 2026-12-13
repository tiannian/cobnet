use super::{RecordClass, RecordType};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DnsRecord {
    pub name: String,
    pub record_type: RecordType,
    pub class: RecordClass,
    /// Cache lifetime in seconds.
    pub ttl: u32,
    /// RDATA in DNS presentation format, e.g. "10 mail.example.org." for MX.
    pub data: String,
}
