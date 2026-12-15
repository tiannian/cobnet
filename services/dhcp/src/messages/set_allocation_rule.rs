use super::{DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use ipnet::{Ipv4Net, Ipv6Net};
use serviceless::{Context, Handler, Message};
use std::net::Ipv4Addr;
use std::ops::RangeInclusive;

#[derive(Clone, Debug)]
pub struct Ipv4AllocationRule {
    pub cidr: Ipv4Net,
    /// Optional inclusive pool within the subnet. Omit to use all usable hosts.
    pub range: Option<RangeInclusive<Ipv4Addr>>,
}

/// Configure allocation for a server interface. Omitted address families remain unchanged.
///
/// ```
/// use dhcp::{Ipv4AllocationRule, SetAllocationRule};
///
/// let rule = SetAllocationRule {
///     interface_name: "br-lan".into(),
///     ipv4: Some(Ipv4AllocationRule {
///         cidr: "192.0.2.0/24".parse().unwrap(),
///         range: Some("192.0.2.10".parse().unwrap()..="192.0.2.100".parse().unwrap()),
///     }),
///     ipv6_prefix: Some("2001:db8:1::/64".parse().unwrap()),
/// };
/// ```
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetAllocationRule {
    pub interface_name: String,
    pub ipv4: Option<Ipv4AllocationRule>,
    /// IPv6 prefix for this server interface, including its prefix length.
    pub ipv6_prefix: Option<Ipv6Net>,
}

#[async_trait]
impl Handler<SetAllocationRule> for DHCPService {
    async fn handle(
        &mut self,
        _message: SetAllocationRule,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
