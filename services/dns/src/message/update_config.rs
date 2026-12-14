use crate::DnsResult;
use crate::{DnsConfig, DnsService};
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Message)]
#[message(result = DnsResult<()>)]
pub struct UpdateConfig {
    pub config: DnsConfig,
}

#[async_trait]
impl Handler<UpdateConfig> for DnsService {
    async fn handle(&mut self, message: UpdateConfig, _ctx: &mut Context<Self>) -> DnsResult<()> {
        let next = self.config.clone().merge(message.config);
        let database_changed = next.record_database != self.config.record_database;
        let servers_changed = next.proxy != self.config.proxy
            || next.upstream_dns_servers != self.config.upstream_dns_servers;
        // Prepare both replacements before changing the running service.
        let storage = if database_changed {
            Some(crate::storage::Storage::open(next.record_database.clone().unwrap()).await?)
        } else {
            None
        };
        if servers_changed {
            self.upstream = crate::upstream::Upstream::new(
                next.upstream_dns_servers.as_deref().unwrap_or_default(),
                next.proxy.as_deref(),
            )
            .await?;
        }
        if let Some(storage) = storage {
            self.storage = storage;
        }
        if servers_changed || database_changed {
            self.cache = Default::default();
            self.generation = self.generation.wrapping_add(1);
        }
        self.cache.resize(next.cache_size.unwrap());
        self.config = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UpstreamDnsServer;

    #[tokio::test]
    async fn updates_upstreams_and_database_path() {
        let dir = tempfile::tempdir().unwrap();
        let initial = dir.path().join("initial.redb");
        let mut service = DnsService::new(DnsConfig {
            record_database: Some(initial.clone()),
            ..Default::default()
        })
        .await
        .unwrap();
        assert!(initial.is_file());
        let mut ctx = Context::new(&service);
        let address = "127.0.0.1:0".parse().unwrap();
        let config = DnsConfig {
            cache_size: Some(10),
            proxy: Some("direct".into()),
            upstream_dns_servers: Some(vec![
                UpstreamDnsServer::Udp(address),
                UpstreamDnsServer::Tcp(address),
                UpstreamDnsServer::Doh {
                    url: "https://127.0.0.1/dns-query".into(),
                },
                UpstreamDnsServer::Dot {
                    address: "[::1]:0".parse().unwrap(),
                    server_name: "dns.example.org".into(),
                },
            ]),
            record_database: Some(dir.path().join("records.redb")),
        };

        let update = UpdateConfig {
            config: config.clone(),
        };
        service.handle(update, &mut ctx).await.unwrap();
        assert!(config.record_database.as_ref().unwrap().is_file());
        assert_eq!(service.config, config);
    }
}
