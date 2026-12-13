mod dns_record;

pub use dns_record::DnsRecord;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordType {
    A,
    AAAA,
    CNAME,
    MX,
    NS,
    PTR,
    SOA,
    SRV,
    TXT,
    CAA,
    HTTPS,
    SVCB,
    DNSKEY,
    DS,
    RRSIG,
    TLSA,
    Unknown(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordClass {
    IN,
    CH,
    HS,
    Unknown(u16),
}
