//! Check path selection separately from comparing the computed allocations.
use super::{common::*, fork, powered, Reverse};
use mw_power::*;

struct Probe(bool);

impl Allocator for Probe {
    fn supports_scheduled_flow(&self) -> bool {
        true
    }

    fn supports_multi_source_windows(&self) -> bool {
        true
    }

    fn supports_ranked_trees(&self) -> bool {
        self.0
    }

    fn allocate(&self, _: &AllocInput) -> Allocation {
        Allocation::default()
    }
}

#[test]
fn changing_allocator_on_the_same_layout_requires_tree_permission() {
    let (grid, loads) = fork();
    let mut plan = ScheduledFlow::default();
    let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
    assert_eq!(
        plan.allocate(&grid, &Probe(true), &loads, &Reverse),
        expected
    );
    assert_eq!(
        plan.allocate(&grid, &Probe(false), &loads, &Reverse),
        Allocation::default()
    );
}

fn line(nodes: usize) -> Grid {
    powered(GridSpec {
        nodes,
        links: (1..nodes).map(|i| cable(i, i - 1, 0, Power::MAX)).collect(),
        sources: (0..nodes).map(|i| free(i, 0, 1, i as u32, 1, 10)).collect(),
        stores: vec![],
    })
}

#[test]
fn zero_cut_with_a_reverse_residual_beyond_unsigned_capacity() {
    let mut grid = line(128);
    let mut plan = ScheduledFlow::default();
    let mut link = grid.remove_cable(1).unwrap();
    link.capacity = 0;
    grid.insert_cable(1, link).unwrap();
    let loads = [
        load(0, 1, 0, 1, 10),
        load(1, 0, 0, 1, 10),
        load(2, 0, 0, 1, 1),
    ];
    let got = plan.allocate(&grid, &Probe(true), &loads, &Reverse);
    assert_eq!(got, FlowAllocator.allocate(&grid.allocation_input(&loads)));
    assert_eq!(got.loads[2].wait, Wait::Link(1));
    assert_eq!(got.link_used[0], 0);
}

#[test]
fn lone_active_generator_retains_the_general_solver_and_deep_chains_do_not() {
    let mut plan = ScheduledFlow::default();
    let loads = [load(0, 1, 0, 1, 10)];
    let mut grid = line(128);
    for i in 1..128 {
        grid.set_free_output(i, 0);
    }
    grid.set_free_output(0, 1);
    assert_eq!(
        plan.allocate(&grid, &Probe(true), &loads, &Reverse),
        Allocation::default()
    );
    super::compare(&mut plan, &grid, &loads);
    // Issue 2048: no depth limit.
    let deep = line(4096);
    let got = plan.allocate(&deep, &Probe(true), &loads, &Reverse);
    assert_eq!(got, FlowAllocator.allocate(&deep.allocation_input(&loads)));
}
