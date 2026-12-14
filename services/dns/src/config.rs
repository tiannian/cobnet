use crate::UpstreamConfigError;
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum UpstreamDnsServer {
    Udp(SocketAddr),

    Tcp(SocketAddr),

    /// DNS over HTTPS, including the HTTPS scheme and query path.
    Doh {
        url: String,
    },

    /// DNS over TLS with a hostname for certificate verification.
    Dot {
        address: SocketAddr,
        server_name: String,
    },
}

impl FromStr for UpstreamDnsServer {
    type Err = UpstreamConfigError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (scheme, endpoint) = value
            .split_once("://")
            .ok_or(UpstreamConfigError::MissingScheme)?;
        match scheme {
            "udp" => Ok(Self::Udp(endpoint.parse()?)),
            "tcp" => Ok(Self::Tcp(endpoint.parse()?)),
            "https" => {
                let uri = value.parse::<http::Uri>()?;
                if uri.host().is_none_or(str::is_empty) || value.contains('#') {
                    return Err(UpstreamConfigError::InvalidHttpsEndpoint);
                }
                Ok(Self::Doh { url: value.into() })
            }
            "tls" => {
                let (addr, name) = endpoint
                    .split_once('#')
                    .ok_or(UpstreamConfigError::MissingHostname)?;
                if name.is_empty() || name.contains(['#', '/', ' ']) {
                    return Err(UpstreamConfigError::InvalidHostname);
                }
                Ok(Self::Dot {
                    address: addr.parse()?,
                    server_name: name.into(),
                })
            }
            _ => Err(UpstreamConfigError::UnsupportedScheme),
        }
    }
}

impl TryFrom<String> for UpstreamDnsServer {
    type Error = UpstreamConfigError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<UpstreamDnsServer> for String {
    fn from(server: UpstreamDnsServer) -> Self {
        use UpstreamDnsServer::*;
        match server {
            Udp(addr) => format!("udp://{addr}"),
            Tcp(addr) => format!("tcp://{addr}"),
            Doh { url } => url,
            Dot {
                address,
                server_name,
            } => format!("tls://{address}#{server_name}"),
        }
    }
}

/// Parse each source separately so omitted fields leave lower-priority values intact.
#[derive(Clone, Debug, PartialEq, Eq, Parser, Serialize, Deserialize)]
pub struct DnsConfig {
    /// DoH and DoT proxy (http://host:port, socks5://host:port, or direct).
    #[arg(long, env = "DNS_PROXY", hide_env_values = true)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,

    /// Comma-separated udp://IP:port, tcp://IP:port, https://host/path or tls://IP:port#host.
    #[arg(long, env = "DNS_UPSTREAM_DNS_SERVERS", value_delimiter = ',')]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream_dns_servers: Option<Vec<UpstreamDnsServer>>,

    /// Path to the redb file containing local DNS records.
    #[arg(long, env = "DNS_RECORD_DATABASE")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_database: Option<PathBuf>,

    /// Maximum cached local and upstream answer sets. Zero disables caching.
    #[arg(long, env = "DNS_CACHE_SIZE")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_size: Option<usize>,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            upstream_dns_servers: Some(Vec::new()),
            record_database: Some("dns.redb".into()),
            cache_size: Some(4096),
            proxy: None,
        }
    }
}

impl DnsConfig {
    /// Later sources replace supplied fields, including an explicitly empty list.
    /// Use `DnsConfig::default().merge(file).merge(DnsConfig::parse())` for CLI > env > file.
    #[must_use]
    pub fn merge(self, overrides: Self) -> Self {
        Self {
            upstream_dns_servers: overrides.upstream_dns_servers.or(self.upstream_dns_servers),
            record_database: overrides.record_database.or(self.record_database),
            cache_size: overrides.cache_size.or(self.cache_size),
            proxy: overrides.proxy.or(self.proxy),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_layers_preserve_omissions_and_allow_clearing() {
        let file: DnsConfig = serde_json::from_str(
            r#"{"upstream_dns_servers":["udp://192.0.2.1:53","tcp://192.0.2.2:53",
                "https://dns.example.org/dns-query","tls://[2001:db8::1]:853#dns.example.org"]}"#,
        )
        .unwrap();
        let json = serde_json::to_string(&file).unwrap();
        assert_eq!(serde_json::from_str::<DnsConfig>(&json).unwrap(), file);
        let clear = serde_json::from_str(r#"{"upstream_dns_servers":[]}"#).unwrap();
        assert_eq!(
            DnsConfig::default().merge(file).merge(clear),
            DnsConfig::default()
        );
        assert!(matches!(
            "tls://192.0.2.1:853".parse::<UpstreamDnsServer>(),
            Err(UpstreamConfigError::MissingHostname)
        ));
    }

    #[test]
    fn cli_overrides_env_and_file() {
        // Isolate environment changes from other tests.
        if std::env::var_os("COBNET_DNS_TEST_CHILD").is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "config::tests::cli_overrides_env_and_file"])
                .env("COBNET_DNS_TEST_CHILD", "1")
                .env("DNS_RECORD_DATABASE", "env.redb")
                .env("DNS_CACHE_SIZE", "17")
                .env(
                    "DNS_UPSTREAM_DNS_SERVERS",
                    "udp://192.0.2.1:53,tcp://192.0.2.2:53",
                )
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }

        let file: DnsConfig = serde_json::from_str(r#"{"record_database":"file.redb"}"#).unwrap();
        let env = file.clone().merge(DnsConfig::parse_from(["dns"]));
        assert_eq!(env.cache_size, Some(17));
        assert_eq!(env.record_database, Some("env.redb".into()));
        assert_eq!(env.upstream_dns_servers.unwrap().len(), 2);

        let cli = DnsConfig::parse_from([
            "dns",
            "--cache-size",
            "0",
            "--record-database",
            "dns.redb",
            "--upstream-dns-servers",
            "https://dns.example.org/dns-query",
        ]);
        let merged = file.merge(cli);
        assert_eq!(merged.cache_size, Some(0));
        assert_eq!(merged.record_database, Some("dns.redb".into()));
        assert!(matches!(
            merged.upstream_dns_servers.as_deref(),
            Some([UpstreamDnsServer::Doh { .. }])
        ));
    }
}
