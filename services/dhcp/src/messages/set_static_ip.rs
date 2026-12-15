use super::{ClientInterface, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};
use std::net::IpAddr;

/// Reserve IPv4 and IPv6 addresses for one client interface.
///
/// ```
/// use dhcp::{ClientInterface, SetStaticIp};
///
/// let request = SetStaticIp {
///     interface: ClientInterface { mac: Some([2, 0, 0, 0, 0, 1]), ..Default::default() },
///     ips: vec!["192.0.2.10".parse().unwrap(), "2001:db8::10".parse().unwrap()],
/// };
/// ```
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetStaticIp {
    pub interface: ClientInterface,
    pub ips: Vec<IpAddr>,
}

#[async_trait]
impl Handler<SetStaticIp> for DHCPService {
    async fn handle(&mut self, _message: SetStaticIp, _ctx: &mut Context<Self>) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
