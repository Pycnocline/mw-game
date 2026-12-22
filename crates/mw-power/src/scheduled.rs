//! Reuse wiring plans and preserve the full solver’s ordered decisions.
mod bus;
mod incremental;
mod islands;
pub use incremental::StarDispatch;
mod prefix;
mod steady;
mod tree;
pub use steady::SteadyFlow;

use crate::{Allocation, Allocator, Grid, LoadReq, PageExecutor};
use islands::Islands;
use std::sync::Weak;

const PAGE: usize = 512;

/// Reusable wiring for a single active grid. Never retains load or energy decisions.
#[derive(Default)]
pub struct ScheduledFlow {
    layout: Weak<()>,
    islands: Option<Islands>,
    tree: Option<tree::Tree>,
}

impl ScheduledFlow {
    /// Rebuild the wiring plans if the layout changed since the last call.
    fn refresh(&mut self, grid: &Grid) {
        let layout = grid.layout_token();
        if !self.layout.ptr_eq(&layout) {
            self.layout = layout;
            self.islands = Islands::build(grid);
            self.tree = if self.islands.is_none() {
                tree::Tree::build(grid)
            } else {
                None
            };
        }
    }

    fn tree(&mut self, grid: &Grid) -> Option<&mut tree::Tree> {
        if grid.topology().directed {
            return None;
        }
        self.refresh(grid);
        self.tree.as_mut()
    }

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
            self.refresh(grid);
            if let Some(plan) = &mut self.tree {
                if allocator.supports_ranked_trees() {
                    let input = grid.allocation_input(loads);
                    return plan
                        .solve(&input)
                        .unwrap_or_else(|| allocator.allocate(&input));
                }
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
