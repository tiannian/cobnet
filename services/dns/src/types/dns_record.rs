use super::{RecordClass, RecordType};
use bytes::Bytes;
use hickory_resolver::proto::{
    ProtoError,
    rr::{RData, Record},
    serialize::binary::{BinEncodable, BinEncoder},
};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DnsRecord {
    pub name: String,
    pub record_type: RecordType,
    pub class: RecordClass,

    /// Cache lifetime in seconds.
    pub ttl: u32,

    /// Standalone DNS wire-format RDATA without RDLENGTH or compression pointers.
    pub data: Bytes,
}

impl DnsRecord {
    fn encode_data(data: &RData) -> Result<Bytes, ProtoError> {
        let mut bytes = Vec::new();
        let mut encoder = BinEncoder::new(&mut bytes);
        // Even two names in a single SOA must not reference one another.
        encoder.set_canonical_form(true);
        data.emit(&mut encoder)?;
        Ok(bytes.into())
    }
}

impl TryFrom<&Record> for DnsRecord {
    type Error = ProtoError;

    fn try_from(record: &Record) -> Result<Self, Self::Error> {
        Ok(Self {
            name: record.name.to_ascii(),
            record_type: u16::from(record.record_type()).into(),
            class: u16::from(record.dns_class).into(),
            ttl: record.ttl,
            data: Self::encode_data(&record.data)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_resolver::proto::rr::{Name, rdata::SOA};

    #[test]
    fn soa_names_are_not_compressed() {
        let soa = SOA::new(
            Name::from_ascii("ns.example.").unwrap(),
            Name::from_ascii("mail.example.").unwrap(),
            1,
            2,
            3,
            4,
            5,
        );
        let data = DnsRecord::encode_data(&RData::SOA(soa)).unwrap();
        assert!(data.starts_with(b"\x02ns\x07example\0\x04mail\x07example\0"));
    }
}
