use super::{RecordClass, RecordType};
use hickory_proto::rr::Record;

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

impl From<&Record> for DnsRecord {
    fn from(record: &Record) -> Self {
        Self {
            name: record.name().to_ascii(),
            record_type: u16::from(record.record_type()).into(),
            class: u16::from(record.dns_class()).into(),
            ttl: record.ttl(),
            data: record.data().to_string(),
        }
    }
}
