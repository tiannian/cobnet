use super::{Allocation, AllocationRequest, DhcpError, DhcpResult};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

/// Propose network settings and cache the request and response in memory.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<Allocation>)]
pub struct PreAllocation {
    pub request: AllocationRequest,
}

#[async_trait]
impl Handler<PreAllocation> for DHCPService {
    async fn handle(
        &mut self,
        _message: PreAllocation,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<Allocation> {
        Err(DhcpError::NotImplemented)
    }
}
