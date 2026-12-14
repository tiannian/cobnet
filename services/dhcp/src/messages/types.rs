use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug)]
pub struct Device {
    /// Administrator-configured name, independent of the client hostname.
    pub name: String,
    pub duid: Option<Vec<u8>>,
    pub interfaces: Vec<NetworkInterface>,
}

#[derive(Clone, Debug)]
pub struct NetworkInterface {
    pub mac: [u8; 6],
    /// Configured DHCPv4 client identifier.
    pub client_id: Option<Vec<u8>>,
    /// DHCPv6 identity association scoped to the device DUID.
    pub iaid: Option<u32>,
}

/// Optional metadata reported by the DHCP client.
/// Use `ClientInfo::default()` when no metadata is available.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientInfo {
    pub hostname: Option<String>,
    pub fqdn: Option<String>,
    pub vendor_class: Option<String>,
    pub user_class: Vec<String>,
    /// Client system architecture code for network boot.
    pub architecture: Option<u16>,
}

#[derive(Clone, Debug)]
pub struct AddressInfo {
    pub ip: IpAddr,
    pub is_static: bool,
    pub lease_expires_at: Option<SystemTime>,
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub duid: Option<Vec<u8>>,
    pub interfaces: Vec<InterfaceInfo>,
    pub first_seen: SystemTime,
    pub last_seen: SystemTime,
}

#[derive(Clone, Debug)]
pub struct InterfaceInfo {
    pub interface: NetworkInterface,
    pub client: ClientInfo,
    /// Static reservations and dynamic leases for this interface.
    pub addresses: Vec<AddressInfo>,
    pub first_seen: SystemTime,
    pub last_seen: SystemTime,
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
    /// A DHCPv6 request may arrive without a link-layer address.
    pub mac: Option<[u8; 6]>,
    pub client_id: Option<Vec<u8>>,
    pub duid: Option<Vec<u8>>,
    pub iaid: Option<u32>,
    pub client: ClientInfo,
    pub version: IpVersion,
    /// Address hints for this IP version. Leave empty for server selection.
    pub requested_ips: Vec<IpAddr>,
    pub requested_options: Vec<OptionId>,
    pub client_options: Vec<DhcpOption>,
}

#[derive(Clone, Debug)]
pub struct AllocatedAddress {
    pub ip: IpAddr,
    pub lease: Duration,
    pub is_static: bool,
}

/// Network settings shared by all addresses in one allocation.
///
/// ```
/// use dhcp::{AllocatedAddress, Allocation, RouterInfo};
/// use std::time::Duration;
///
/// let allocation = Allocation {
///     addresses: vec![
///         AllocatedAddress {
///             ip: "2001:db8::1".parse().unwrap(),
///             lease: Duration::from_secs(86400),
///             is_static: true,
///         },
///         AllocatedAddress {
///             ip: "2001:db8::2".parse().unwrap(),
///             lease: Duration::from_secs(3600),
///             is_static: false,
///         },
///     ],
///     router: RouterInfo::default(),
///     options: vec![],
/// };
/// ```
#[derive(Clone, Debug)]
pub struct Allocation {
    pub addresses: Vec<AllocatedAddress>,
    pub router: RouterInfo,
    pub options: Vec<DhcpOption>,
}
