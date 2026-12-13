use hickory_proto::op::ResponseCode;
use thiserror::Error;
use tokio_rustls::rustls;

pub type DnsResult<T> = Result<T, DnsError>;

#[derive(Debug, Error)]
pub enum DnsError {
    #[error("cannot migrate legacy DNS record {name} ({record_type:?}): {source}")]
    LegacyRecord {
        name: String,
        record_type: crate::RecordType,
        source: Box<hickory_proto::serialize::txt::ParseError>,
    },

    #[error("failed to open DNS database: {0}")]
    Database(#[from] redb::DatabaseError),

    #[error("DNS transaction failed: {0}")]
    Transaction(#[from] redb::TransactionError),

    #[error("DNS table error: {0}")]
    Table(#[from] redb::TableError),

    #[error("DNS storage error: {0}")]
    Storage(#[from] redb::StorageError),

    #[error("DNS commit failed: {0}")]
    Commit(#[from] redb::CommitError),

    #[error("DNS record codec error: {0}")]
    Codec(#[from] postcard::Error),

    #[error("DNS database task failed: {0}")]
    Task(#[from] tokio::task::JoinError),

    #[error("DNS network I/O failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("upstream DNS request timed out")]
    Timeout(#[from] tokio::time::error::Elapsed),

    #[error("DNS protocol error: {0}")]
    Protocol(#[from] hickory_proto::ProtoError),

    #[error("DoH request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("invalid DoT server name: {0}")]
    ServerName(#[from] rustls::pki_types::InvalidDnsNameError),

    #[error("TLS configuration failed: {0}")]
    TlsConfig(#[from] rustls::Error),

    #[error("DNS message exceeds 65535 bytes")]
    MessageTooLarge,

    #[error("invalid upstream DNS response")]
    InvalidResponse,

    #[error("DNS upstream returned {0}")]
    Upstream(ResponseCode),
}

#[derive(Debug, Error)]
pub enum UpstreamConfigError {
    #[error("missing DNS scheme")]
    MissingScheme,

    #[error("expected udp://, tcp://, https:// or tls://")]
    UnsupportedScheme,

    #[error("expected IP:port: {0}")]
    Address(#[from] std::net::AddrParseError),

    #[error("invalid DoH URL: {0}")]
    Uri(#[from] http::uri::InvalidUri),

    #[error("expected an HTTPS URL without a fragment")]
    InvalidHttpsEndpoint,

    #[error("expected tls://IP:port#hostname")]
    MissingHostname,

    #[error("invalid TLS server name")]
    InvalidHostname,
}
