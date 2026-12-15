use super::{ClientInterface, DhcpError, DhcpOption, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetCustomOption {
    pub interface: ClientInterface,
    pub option: DhcpOption,
}

#[async_trait]
impl Handler<SetCustomOption> for DHCPService {
    async fn handle(
        &mut self,
        _message: SetCustomOption,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
