use super::{DhcpConfig, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct UpdateConfig {
    pub config: DhcpConfig,
}

#[async_trait]
impl Handler<UpdateConfig> for DHCPService {
    async fn handle(&mut self, _message: UpdateConfig, _ctx: &mut Context<Self>) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
