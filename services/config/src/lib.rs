use async_trait::async_trait;
use serviceless::{Context, Handler, Message, Service, service};

pub struct ConfigService;

#[service(name = "config")]
impl Service for ConfigService {}

#[derive(Message)]
#[message(result = ())]
pub struct ReloadConfig;

#[async_trait]
impl Handler<ReloadConfig> for ConfigService {
    async fn handle(&mut self, _message: ReloadConfig, _ctx: &mut Context<Self>) {
        // TODO: Reload configuration once a source is defined.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn handles_reload_config() {
        let service = ConfigService;
        let (address, run) = Context::new(&service).run(service);
        let task = tokio::spawn(run);

        address.call(ReloadConfig).await.unwrap();
        address.close_service();
        task.await.unwrap();
    }
}
