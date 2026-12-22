//! Issue 1820: one battery must not push a whole tree grid back to per-request search.
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `FlowAllocator` that counts how often the scheduled path gives up on a plan.
#[derive(Default)]
struct Counting(AtomicUsize);

impl Allocator for Counting {
    fn supports_scheduled_flow(&self) -> bool {
        true
    }
    fn supports_ranked_trees(&self) -> bool {
        true
    }
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.0.fetch_add(1, Ordering::Relaxed);
        FlowAllocator.allocate(input)
    }
}

struct Serial;

impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            f(i * size, page);
        }
    }
}

// 80 generators along a trunk with a consumer branch each, plus batteries of
// both charge modes: one mid-trunk, one on a branch and one at the far end.
fn site() -> (Grid, Vec<LoadReq>) {
    let (teeth, mut links, mut sources, mut loads) = (80, Vec::new(), Vec::new(), Vec::new());
    for i in 0..teeth {
        if i > 0 {
            links.push(cable(i, i - 1, 0, 40));
        }
        links.push(cable(teeth + i, i, 0, 9));
        sources.push(free(i, 0, 4, i as u32, (i % 3) as u8, 6));
        let demand = if i % 7 == 0 { 9 } else { 4 };
        loads.push(load(i, teeth + i, 0, 4, demand));
    }
    let stores = vec![
        store(40, 0, 4, 500, 0, ChargeMode::Any),
        store(teeth + 5, 0, 4, 500, 0, ChargeMode::FreeOnly),
        store(79, 0, 4, 500, 0, ChargeMode::Any),
    ];
    let mut grid = Grid::new(GridSpec {
        nodes: 2 * teeth,
        links,
        sources,
        stores,
    });
    for i in 0..teeth {
        grid.set_free_output(i, 6);
    }
    (grid, loads)
}

#[test]
fn batteries_keep_the_tree_plan_and_every_allocation_field() {
    let (mut grid, loads) = site();
    let counting = Counting::default();
    let mut plan = ScheduledFlow::default();
    let (mut charged, mut discharged) = (false, false);
    // Full output, then a blackout of most generators, then recovery.
    for step in 0..30 {
        for i in 0..80 {
            let dark = (10..20).contains(&step) && i % 4 != 0;
            grid.set_free_output(i, if dark { 0 } else { 6 });
        }
        let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
        let actual = plan.allocate(&grid, &counting, &loads, &Serial);
        assert_eq!(actual, expected, "step {step}");
        charged |= actual.store_in.iter().any(|&p| p > 0);
        discharged |= actual.store_out.iter().any(|&p| p > 0);
        grid.advance(&actual, 50);
    }
    assert!(charged && discharged);
    assert_eq!(
        counting.0.load(Ordering::Relaxed),
        0,
        "fell back to per-request search"
    );
}

// 储能挂了附加端口时分级计划让位给通用求解器，结果仍与之一致。
#[test]
fn a_multi_port_battery_falls_back_to_the_full_solver() {
    let (mut grid, loads) = site();
    grid.add_store_port(0, port(150, 0, 4, 10));
    let counting = Counting::default();
    let mut plan = ScheduledFlow::default();
    for step in 0..10 {
        let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
        let actual = plan.allocate(&grid, &counting, &loads, &Serial);
        assert_eq!(actual, expected, "step {step}");
        grid.advance(&actual, 50);
    }
    assert_eq!(counting.0.load(Ordering::Relaxed), 10);
}
