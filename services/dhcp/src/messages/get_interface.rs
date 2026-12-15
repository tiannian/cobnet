use super::{ClientInterface, DhcpResult, InterfaceId};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Look up the latest known identifiers without registering a new interface.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<Option<ClientInterface>>)]
pub struct GetInterface {
    pub interface_id: InterfaceId,
}

#[async_trait]
impl Handler<GetInterface> for DHCPService {
    async fn handle(
        &mut self,
        message: GetInterface,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<Option<ClientInterface>> {
        Ok(self.interfaces.get(message.interface_id).cloned())
    }
}
