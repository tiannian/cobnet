pub use crate::config::DhcpConfig;
mod allocated;
mod get_interface;
mod list_interface;
mod pre_allocation;
mod resolve_interface;
mod set_allocation_rule;
mod set_custom_option;
mod set_pxe_config;
mod set_router_info;
mod set_static_ip;
mod types;
mod update_config;
pub use allocated::Allocated;
pub use get_interface::GetInterface;
pub use list_interface::{AddressInfo, InterfaceInfo, InterfacePage, ListInterface};
pub use pre_allocation::PreAllocation;
pub(crate) use resolve_interface::InterfaceRegistry;
pub use resolve_interface::ResolveInterface;
pub use set_allocation_rule::{Ipv4AllocationRule, SetAllocationRule};
pub use set_custom_option::SetCustomOption;
pub use set_pxe_config::SetPXEConfig;
pub use set_router_info::SetRouterInfo;
pub use set_static_ip::SetStaticIp;
pub use types::*;
pub use update_config::UpdateConfig;

#[derive(Debug, thiserror::Error)]
pub enum DhcpError {
    #[error("expected a MAC, client ID, or DUID with IAID")]
    InvalidInterface,
    #[error("identifiers refer to different client interfaces")]
    InterfaceConflict,
    #[error("DHCP operation is not implemented")]
    NotImplemented,
}

pub type DhcpResult<T> = Result<T, DhcpError>;
