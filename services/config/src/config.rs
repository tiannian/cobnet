use clap::Parser;
use dns::DnsConfig;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Parser, Serialize, Deserialize)]
#[command(about = "Serve DNS queries over UDP")]
pub struct Config {
    #[command(flatten)]
    pub dns: DnsConfig,
    #[command(flatten)]
    #[serde(default)]
    pub listener: listener::ListenerConfig,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_flattens_dns_but_serde_keeps_it_nested() {
        let config = Config::try_parse_from([
            "cobnetd",
            "--dns-listen",
            "127.0.0.1:5300",
            "--record-database",
            "test.redb",
            "--upstream-dns-servers",
            "udp://192.0.2.1:53",
        ])
        .unwrap();
        let json = serde_json::json!({
            "listener": {"dns_listen": "127.0.0.1:5300"},
            "dns": {
                "record_database": "test.redb",
                "upstream_dns_servers": ["udp://192.0.2.1:53"]
            }
        });
        assert_eq!(serde_json::to_value(&config).unwrap(), json);
        assert_eq!(serde_json::from_value::<Config>(json).unwrap(), config);
    }
}
