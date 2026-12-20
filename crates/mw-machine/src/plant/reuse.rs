//! The event driver can ask for the same allocation before and after an
//! event. Only reuse the electrical decision, never the machine or client step.

use super::Plant;
use mw_power::{Allocation, LoadReq, Power};
use std::sync::Arc;

pub(super) struct Decision {
    layout: std::sync::Weak<()>,
    sources: Vec<Power>,
    stored: Vec<Power>,
    loads: Vec<LoadReq>,
    result: Arc<Allocation>,
}

impl Plant {
    pub(super) fn dispatch(&mut self, loads: &[LoadReq]) -> Arc<Allocation> {
        if !self.allocator.supports_flow_windows() || loads.is_empty() {
            return Arc::new(self.grid.allocate(self.allocator.as_ref(), loads));
        }
        // A weak identity cannot alias a different layout even after grid replacement.
        // Fuel and storage can change without a new layout. Compare actual availability.
        let layout = self.grid.layout_token();
        if let Some(last) = &self.previous {
            if last.layout.ptr_eq(&layout)
                && last.loads == loads
                && self.grid.matches_supply(&last.sources, &last.stored)
            {
                return last.result.clone();
            }
        }
        let input = self.grid.allocation_input(loads);
        let result = Arc::new(self.allocator.allocate(&input));
        self.previous = Some(Box::new(Decision {
            layout,
            sources: input.source_avail,
            stored: input.store_avail,
            loads: loads.to_vec(),
            result: result.clone(),
        }));
        result
    }
}

#[cfg(test)]
mod tests;
