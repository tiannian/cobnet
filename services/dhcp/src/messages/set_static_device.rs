use super::{Device, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};
use std::net::IpAddr;

#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetStaticDevice {
    pub device: Device,
    pub ip: IpAddr,
}

#[async_trait]
impl Handler<SetStaticDevice> for DHCPService {
    async fn handle(
        &mut self,
        _message: SetStaticDevice,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
