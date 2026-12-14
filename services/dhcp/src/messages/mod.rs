pub use crate::config::DhcpConfig;
mod allocated;
mod list_device;
mod pre_allocation;
mod set_allocation_rule;
mod set_custom_option;
mod set_device;
mod set_pxe_config;
mod set_router_info;
mod set_static_ip;
mod types;
mod update_config;
pub use allocated::Allocated;
pub use list_device::{DevicePage, ListDevice};
pub use pre_allocation::PreAllocation;
pub use set_allocation_rule::{Ipv4AllocationRule, SetAllocationRule};
pub use set_custom_option::SetCustomOption;
pub use set_device::SetDevice;
pub use set_pxe_config::SetPXEConfig;
pub use set_router_info::SetRouterInfo;
pub use set_static_ip::SetStaticIp;
pub use types::*;
pub use update_config::UpdateConfig;

#[derive(Debug, thiserror::Error)]
pub enum DhcpError {
    #[error("DHCP operation is not implemented")]
    NotImplemented,
}

pub type DhcpResult<T> = Result<T, DhcpError>;
