use clap::Parser;
use dns::DnsConfig;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Parser, Serialize, Deserialize)]
pub struct Config {
    #[command(flatten)]
    pub dns: DnsConfig,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_flattens_dns_but_serde_keeps_it_nested() {
        let config = Config::try_parse_from([
            "cobnetd",
            "--record-database",
            "test.redb",
            "--upstream-dns-servers",
            "udp://192.0.2.1:53",
        ])
        .unwrap();
        let json = serde_json::json!({
            "dns": {
                "record_database": "test.redb",
                "upstream_dns_servers": ["udp://192.0.2.1:53"]
            }
        });
        assert_eq!(serde_json::to_value(&config).unwrap(), json);
        assert_eq!(serde_json::from_value::<Config>(json).unwrap(), config);
    }
}
