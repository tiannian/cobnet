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
        if next.record_database != self.config.record_database {
            self.storage =
                crate::storage::Storage::open(next.record_database.clone().unwrap()).await?;
        }
        if next.upstream_dns_servers != self.config.upstream_dns_servers
            || next.record_database != self.config.record_database
        {
            self.upstream
                .retain_servers(next.upstream_dns_servers.as_deref().unwrap_or_default());
            self.cache = Default::default();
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
        let address = "192.0.2.1:53".parse().unwrap();
        let config = DnsConfig {
            cache_size: Some(10),
            upstream_dns_servers: Some(vec![
                UpstreamDnsServer::Udp(address),
                UpstreamDnsServer::Tcp(address),
                UpstreamDnsServer::Doh {
                    url: "https://dns.example.org/dns-query".into(),
                },
                UpstreamDnsServer::Dot {
                    address: "[2001:db8::1]:853".parse().unwrap(),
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
