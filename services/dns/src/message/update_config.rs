use crate::{DnsConfig, DnsService};
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Message)]
#[message(result = ())]
pub struct UpdateConfig {
    pub config: DnsConfig,
}

#[async_trait]
impl Handler<UpdateConfig> for DnsService {
    async fn handle(&mut self, message: UpdateConfig, _ctx: &mut Context<Self>) {
        self.config = std::mem::take(&mut self.config).merge(message.config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UpstreamDnsServer;

    #[tokio::test]
    async fn updates_upstreams_and_database_path() {
        let mut service = DnsService::default();
        let mut ctx = Context::new(&service);
        let address = "192.0.2.1:53".parse().unwrap();
        let config = DnsConfig {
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
            record_database: Some("data/records.redb".into()),
        };

        let update = UpdateConfig {
            config: config.clone(),
        };
        service.handle(update, &mut ctx).await;
        assert_eq!(service.config, config);
    }
}
