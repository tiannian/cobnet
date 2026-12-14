use super::{DhcpError, DhcpResult, InterfaceInfo};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};

use std::num::NonZeroUsize;
use std::ops::Range;

/// List one page of known interfaces, including static and dynamic bindings.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<InterfacePage>)]
pub struct ListInterface {
    /// One-based page number.
    pub page: NonZeroUsize,
    pub page_size: NonZeroUsize,
}

impl ListInterface {
    /// Index range in a stable interface ordering. Out-of-range pages are empty.
    pub fn range(&self, total: usize) -> Range<usize> {
        let size = self.page_size.get();
        let start = (self.page.get() - 1).saturating_mul(size).min(total);
        start..start.saturating_add(size).min(total)
    }
}

#[derive(Clone, Debug)]
pub struct InterfacePage {
    pub interfaces: Vec<InterfaceInfo>,
    /// Number of interfaces across all pages.
    pub total: usize,
    pub page: NonZeroUsize,
    pub page_size: NonZeroUsize,
}

#[async_trait]
impl Handler<ListInterface> for DHCPService {
    async fn handle(
        &mut self,
        _message: ListInterface,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<InterfacePage> {
        Err(DhcpError::NotImplemented)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ranges_are_bounded_by_total() {
        let request = |page| ListInterface {
            page: NonZeroUsize::new(page).unwrap(),
            page_size: NonZeroUsize::new(10).unwrap(),
        };
        assert_eq!(request(1).range(0), 0..0);
        assert_eq!(request(1).range(23), 0..10);
        assert_eq!(request(2).range(23), 10..20);
        assert_eq!(request(3).range(23), 20..23);
        assert_eq!(request(4).range(23), 23..23);
        assert_eq!(request(usize::MAX).range(23), 23..23);
    }
}
