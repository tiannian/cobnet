use super::{ClientInterface, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetPXEConfig {
    pub interface: ClientInterface,
    pub boot_server: String,
    pub boot_file: String,
}

#[async_trait]
impl Handler<SetPXEConfig> for DHCPService {
    async fn handle(&mut self, _message: SetPXEConfig, _ctx: &mut Context<Self>) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
