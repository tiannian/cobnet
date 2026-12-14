use super::{DeviceInfo, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// List all known devices, including static and dynamic bindings.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<Vec<DeviceInfo>>)]
pub struct ListDevice;

#[async_trait]
impl Handler<ListDevice> for DHCPService {
    async fn handle(
        &mut self,
        _message: ListDevice,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<Vec<DeviceInfo>> {
        Err(DhcpError::NotImplemented)
    }
}
