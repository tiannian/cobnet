mod dns_record;

pub use dns_record::DnsRecord;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordClass {
    IN,

    CH,

    HS,

    Unknown(u16),
}

macro_rules! dns_codes {
    ($ty:ident, $($variant:ident = $code:literal),+) => {
        impl From<$ty> for u16 {
            fn from(value: $ty) -> Self {
                match value { $($ty::$variant => $code,)+ $ty::Unknown(n) => n }
            }
        }
        impl From<u16> for $ty {
            fn from(value: u16) -> Self {
                match value { $($code => Self::$variant,)+ n => Self::Unknown(n) }
            }
        }
    };
}
dns_codes!(RecordClass, IN = 1, CH = 3, HS = 4);
dns_codes!(
    RecordType,
    A = 1,
    AAAA = 28,
    CNAME = 5,
    MX = 15,
    NS = 2,
    PTR = 12,
    SOA = 6,
    SRV = 33,
    TXT = 16,
    CAA = 257,
    HTTPS = 65,
    SVCB = 64,
    DNSKEY = 48,
    DS = 43,
    RRSIG = 46,
    TLSA = 52
);
