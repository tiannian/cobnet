use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpstreamDnsServer {
    Udp(SocketAddr),
    Tcp(SocketAddr),
    /// DNS over HTTPS, including the HTTPS scheme and query path.
    Doh {
        url: String,
    },
    /// DNS over TLS with a hostname for SNI and certificate verification.
    Dot {
        address: SocketAddr,
        server_name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsConfig {
    pub upstream_dns_servers: Vec<UpstreamDnsServer>,
    /// Path to the redb file containing local DNS records.
    pub record_database: PathBuf,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            upstream_dns_servers: Vec::new(),
            record_database: PathBuf::from("dns.redb"),
        }
    }
}
