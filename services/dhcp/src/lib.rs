//! DHCP service.

use serviceless::{Service, service};

pub struct DHCPService {}

#[service(name = "dhcp")]
impl Service for DHCPService {}
