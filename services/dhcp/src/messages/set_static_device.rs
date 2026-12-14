use super::{Device, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};
use std::net::IpAddr;

/// Reserve IPv4 and IPv6 addresses for one logical device.
///
/// ```
/// use dhcp::{Device, SetStaticDevice};
///
/// let request = SetStaticDevice {
///     device: Device {
///         name: "workstation".into(),
///         macs: vec![[2, 0, 0, 0, 0, 1], [2, 0, 0, 0, 0, 2]],
///         client_id: Some(b"workstation".to_vec()),
///         duid: None,
///     },
///     ips: vec!["192.0.2.10".parse().unwrap(), "2001:db8::10".parse().unwrap()],
/// };
/// ```
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetStaticDevice {
    pub device: Device,
    pub ips: Vec<IpAddr>,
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
