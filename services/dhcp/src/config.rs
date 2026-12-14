use clap::Parser;
use clap::builder::TypedValueParser;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq, Parser, Serialize, Deserialize)]
pub struct DhcpConfig {
    /// Default lease duration in seconds (24 hours by default).
    #[arg(long, env = "DHCP_DEFAULT_LEASE", value_parser = clap::value_parser!(u64).map(Duration::from_secs))]
    #[serde(default, skip_serializing_if = "Option::is_none", with = "seconds")]
    pub default_lease: Option<Duration>,
}

impl Default for DhcpConfig {
    fn default() -> Self {
        Self {
            default_lease: Some(Duration::from_secs(86_400)),
        }
    }
}

impl DhcpConfig {
    /// Apply sources in order with defaults, file, then CLI and environment.
    #[must_use]
    pub fn merge(self, overrides: Self) -> Self {
        Self {
            default_lease: overrides.default_lease.or(self.default_lease),
        }
    }
}

mod seconds {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::Duration;

    pub fn serialize<S: Serializer>(
        value: &Option<Duration>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.map(|lease| lease.as_secs()).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Duration>, D::Error> {
        Ok(Option::<u64>::deserialize(deserializer)?.map(Duration::from_secs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lease_sources_merge_in_seconds() {
        let empty: DhcpConfig = serde_json::from_str("{}").unwrap();
        let defaults = DhcpConfig::default().merge(empty.clone());
        assert_eq!(defaults.default_lease, Some(Duration::from_secs(86_400)));
        let file = serde_json::from_str(r#"{"default_lease":7200}"#).unwrap();
        let config = defaults.merge(file).merge(empty);
        assert_eq!(config.default_lease, Some(Duration::from_secs(7200)));
        let cli = DhcpConfig::parse_from(["dhcp", "--default-lease", "3600"]);
        assert_eq!(
            serde_json::to_string(&config.merge(cli)).unwrap(),
            r#"{"default_lease":3600}"#
        );
    }
}
