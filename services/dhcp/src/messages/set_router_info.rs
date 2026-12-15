use super::{DhcpError, DhcpResult, InterfaceId, RouterInfo};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetRouterInfo {
    pub interface_id: InterfaceId,
    pub router: RouterInfo,
}

#[async_trait]
impl Handler<SetRouterInfo> for DHCPService {
    async fn handle(
        &mut self,
        _message: SetRouterInfo,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
