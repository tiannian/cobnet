pub mod config;
pub mod message;

pub use config::Config;
pub use message::ReloadConfig;
use serviceless::{Service, service};

pub struct ConfigService;

#[service(name = "config")]
impl Service for ConfigService {}
