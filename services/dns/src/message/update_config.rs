use crate::DnsService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Message)]
#[message(result = ())]
pub struct UpdateConfig;

#[async_trait]
impl Handler<UpdateConfig> for DnsService {
    async fn handle(&mut self, _message: UpdateConfig, _ctx: &mut Context<Self>) {
        // TODO: Apply DNS configuration once its format is defined.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn handles_update_config() {
        let service = DnsService::default();
        let (address, run) = Context::new(&service).run(service);
        let task = tokio::spawn(run);

        address.call(UpdateConfig).await.unwrap();
        address.close_service();
        task.await.unwrap();
    }
}
