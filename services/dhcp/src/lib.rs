//! DHCP service.

pub mod config;
pub mod messages;
pub use messages::*;

use serviceless::{Service, service};

pub struct DHCPService {}

#[service(name = "dhcp")]
impl Service for DHCPService {}
