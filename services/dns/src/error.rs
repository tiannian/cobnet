use thiserror::Error;

pub type DnsResult<T> = Result<T, DnsError>;

#[derive(Debug, Error)]
pub enum DnsError {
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

    #[error("DNS protocol error: {0}")]
    Protocol(#[from] hickory_resolver::proto::ProtoError),

    #[error("upstream DNS error: {0}")]
    Upstream(#[from] hickory_resolver::net::NetError),

    #[error(transparent)]
    Config(#[from] UpstreamConfigError),

    #[error("upstream DNS returned no response")]
    MissingResponse,
}

#[derive(Debug, Error)]
pub enum UpstreamConfigError {
    #[error("expected direct, http://host:port or socks5://host:port without credentials")]
    InvalidProxy,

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
