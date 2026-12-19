//! The event driver can ask for the same allocation before and after an
//! event. Only reuse the electrical decision, never the machine or client step.

use super::Plant;
use mw_power::{Allocation, GridSpec, LoadReq, Power};

pub(super) struct Decision {
    spec: GridSpec,
    sources: Vec<Power>,
    stored: Vec<Power>,
    loads: Vec<LoadReq>,
    result: Allocation,
}

impl Plant {
    pub(super) fn dispatch(&mut self, loads: &[LoadReq]) -> Allocation {
        if !self.allocator.supports_flow_windows() || loads.is_empty() {
            return self.grid.allocate(self.allocator.as_ref(), loads);
        }
        // The allocator belongs to this plant for its entire lifetime. Grids
        // can be exchanged or edited in place, so neither address nor length
        // identifies a network. Topology follows from spec, room from spec
        // and stored energy. Exact comparison includes port order and IDs.
        let input = self.grid.allocation_input(loads);
        if let Some(last) = &self.previous {
            if last.loads == loads
                && last.sources == input.source_avail
                && last.stored == input.store_avail
                && &last.spec == input.spec
            {
                return last.result.clone();
            }
        }
        let result = self.allocator.allocate(&input);
        self.previous = Some(Box::new(Decision {
            spec: input.spec.clone(),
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
