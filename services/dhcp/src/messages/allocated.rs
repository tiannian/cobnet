use super::{Allocation, AllocationRequest, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Confirm network settings. Persist client interface identity, client metadata, observation times,
/// IP and lease only for dynamic bindings.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<Allocation>)]
pub struct Allocated {
    pub request: AllocationRequest,
}

#[async_trait]
impl Handler<Allocated> for DHCPService {
    async fn handle(
        &mut self,
        _message: Allocated,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<Allocation> {
        Err(DhcpError::NotImplemented)
    }
}
