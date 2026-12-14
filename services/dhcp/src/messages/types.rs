use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, Default)]
pub struct DhcpConfig {
    pub default_lease: Option<Duration>,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub mac: [u8; 6],
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub device: Device,
    pub ip: IpAddr,
    pub is_static: bool,
    pub lease_expires_at: Option<SystemTime>,
}

#[derive(Clone, Debug, Default)]
pub struct RouterInfo {
    pub ipv4_gateway: Option<Ipv4Addr>,
    pub ipv6_gateway: Option<Ipv6Addr>,
    pub dns_servers: Vec<IpAddr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OptionId {
    V4(u8),
    V6(u16),
}

#[derive(Clone, Debug)]
pub struct DhcpOption {
    pub id: OptionId,
    pub value: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpVersion {
    V4,
    V6,
}

#[derive(Clone, Debug)]
pub struct AllocationRequest {
    pub device: Device,
    pub version: IpVersion,
    pub requested_ip: Option<IpAddr>,
    pub requested_options: Vec<OptionId>,
    pub client_options: Vec<DhcpOption>,
}

#[derive(Clone, Debug)]
pub struct Allocation {
    pub ip: IpAddr,
    pub lease: Duration,
    pub router: RouterInfo,
    pub options: Vec<DhcpOption>,
}
