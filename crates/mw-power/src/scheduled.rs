//! Disjoint dispatch uses the host pool and the same priority order as the full solver.
mod bus;
mod incremental;
mod islands;
pub use incremental::StarDispatch;
mod prefix;

use crate::{Allocation, Allocator, Grid, LoadReq, PageExecutor};
use islands::Islands;
use std::sync::Weak;

const PAGE: usize = 512;

/// Reusable wiring for a single active grid. Never retains load or energy decisions.
#[derive(Default)]
pub struct ScheduledFlow {
    layout: Weak<()>,
    islands: Option<Islands>,
}

impl ScheduledFlow {
    /// Allocate an ordered batch. Only explicitly compatible allocators may skip
    /// the full solver. On any unproven priority or capacity constraint, retry
    /// the original immutable input in its entirety.
    pub fn allocate(
        &mut self,
        grid: &Grid,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Allocation {
        if allocator.supports_scheduled_flow() && !loads.is_empty() && !grid.topology().directed {
            let layout = grid.layout_token();
            if !self.layout.ptr_eq(&layout) {
                self.layout = layout;
                self.islands = Islands::build(grid);
            }
            if let Some(plan) = &mut self.islands {
                if let Some(result) = plan.solve(grid, loads, pool) {
                    return result;
                }
            } else if loads.len() >= 2 * PAGE {
                let spec = grid.spec();
                let fast = if spec.nodes == 1 && spec.links.is_empty() {
                    bus::allocate(grid, loads, pool)
                } else if spec.sources.len() == 1 && spec.links.len() + 1 == spec.nodes {
                    prefix::allocate(grid, loads, pool)
                        .or_else(|| grid.allocate_star(loads, pool, PAGE))
                } else {
                    None
                };
                if let Some(result) = fast {
                    return result;
                }
            }
        }
        allocator.allocate(&grid.allocation_input(loads))
    }
}
