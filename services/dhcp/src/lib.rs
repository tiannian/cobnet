//! DHCP service.

pub mod config;
pub mod messages;
pub use messages::*;

use serviceless::{Service, service};

#[derive(Default)]
pub struct DHCPService {
    interfaces: messages::InterfaceRegistry,
}

#[service(name = "dhcp")]
impl Service for DHCPService {}
