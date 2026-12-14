use super::{Device, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Associate interfaces with one device. Use [`crate::SetStaticIp`] for reservations.
///
/// ```
/// use dhcp::{Device, NetworkInterface, SetDevice, SetStaticIp};
///
/// let wired = NetworkInterface {
///     mac: [2, 0, 0, 0, 0, 1],
///     client_id: Some(b"wired".to_vec()),
///     iaid: Some(1),
/// };
/// let wireless = NetworkInterface {
///     mac: [2, 0, 0, 0, 0, 2],
///     client_id: Some(b"wireless".to_vec()),
///     iaid: Some(2),
/// };
/// let reservation = SetStaticIp {
///     mac: wired.mac,
///     ips: vec!["192.0.2.10".parse().unwrap(), "2001:db8::10".parse().unwrap()],
/// };
/// let request = SetDevice {
///     device: Device {
///         name: "workstation".into(),
///         duid: Some(vec![0, 3, 0, 1, 2, 0, 0, 0, 0, 1]),
///         interfaces: vec![wired, wireless],
///     },
/// };
/// ```
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<()>)]
pub struct SetDevice {
    pub device: Device,
}

#[async_trait]
impl Handler<SetDevice> for DHCPService {
    async fn handle(&mut self, _message: SetDevice, _ctx: &mut Context<Self>) -> DhcpResult<()> {
        Err(DhcpError::NotImplemented)
    }
}
