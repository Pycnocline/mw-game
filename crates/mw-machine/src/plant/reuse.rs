//! Reuse the electrical decision only. Every client and machine still sees the event.
use super::Plant;
use mw_power::{Allocation, Allocator, Grid, LoadReq, PageExecutor, ScheduledFlow};
use std::sync::{Arc, Weak};

#[derive(Default)]
pub(super) struct Decision {
    layout: Weak<()>,
    supply: Weak<()>,
    loads: Vec<LoadReq>,
    result: Arc<Allocation>,
    plan: ScheduledFlow,
}

impl Plant {
    /// 不复用排线方案的完整求解，测试里当对照。
    #[cfg(test)]
    pub(super) fn dispatch(&mut self, loads: &[LoadReq]) -> Arc<Allocation> {
        self.cached(loads, |grid, allocator, _| {
            allocator.allocate(&grid.allocation_input(loads))
        })
    }

    // 调用方已核实所有申请页没有变化，且本轮没有额外负载。
    pub(super) fn unchanged_dispatch(&self) -> bool {
        self.previous.as_ref().is_some_and(|last| {
            Arc::ptr_eq(&self.flows, &last.result)
                && last.layout.ptr_eq(&self.grid.layout_token())
                && last.supply.ptr_eq(&self.grid.supply_token())
        })
    }

    pub(super) fn dispatch_scheduled(
        &mut self,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Arc<Allocation> {
        self.cached(loads, |grid, allocator, plan| {
            plan.allocate(grid, allocator, loads, pool)
        })
    }

    fn cached(
        &mut self,
        loads: &[LoadReq],
        allocate: impl FnOnce(&Grid, &dyn Allocator, &mut ScheduledFlow) -> Allocation,
    ) -> Arc<Allocation> {
        if !self.allocator.supports_flow_windows() {
            return Arc::new(self.grid.allocate(self.allocator.as_ref(), loads));
        }
        let layout = self.grid.layout_token();
        let supply = self.grid.supply_token();
        let last = self.previous.get_or_insert_with(Box::default);
        if last.layout.ptr_eq(&layout) && last.supply.ptr_eq(&supply) && last.loads == loads {
            return last.result.clone();
        }
        let result = Arc::new(allocate(
            &self.grid,
            self.allocator.as_ref(),
            &mut last.plan,
        ));
        last.layout = layout;
        last.supply = supply;
        last.loads.clear();
        last.loads.extend_from_slice(loads);
        last.result = result.clone();
        result
    }
}

#[cfg(test)]
mod tests;
