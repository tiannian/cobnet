use super::{DhcpError, DhcpResult, InterfaceId};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};
use std::net::IpAddr;

/// Reserve IPv4 and IPv6 addresses for one client interface.
///
/// ```
/// use dhcp::{InterfaceId, SetStaticIp};
///
/// # fn reserve(interface_id: InterfaceId) {
/// let request = SetStaticIp {
///     interface_id,
///     ips: vec!["192.0.2.10".parse().unwrap(), "2001:db8::10".parse().unwrap()],
/// };
/// # }
/// ```
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetStaticIp {
    pub interface_id: InterfaceId,
    pub ips: Vec<IpAddr>,
}

#[async_trait]
impl Handler<SetStaticIp> for DHCPService {
    async fn handle(&mut self, _message: SetStaticIp, _ctx: &mut Context<Self>) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
