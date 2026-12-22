//! Long plain cable runs are folded into one edge. Every answer, including which
//! cable gets the blame, must still match the per-request search on the full grid.
#[allow(dead_code)]
mod common;
use common::forests::*;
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

#[test]
fn folded_runs_match_the_full_search_as_new_machines_join() {
    let (mut plans, mut cuts, mut charged) = (0, 0, 0);
    for seed in 1..=400 {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let mut grid = forest(&mut rng);
        let allocator = Counting::default();
        let mut plan = ScheduledFlow::default();
        let nodes = grid.spec().nodes;
        let mut loads: Vec<LoadReq> = Vec::new();
        for round in 0..6 {
            refill(&mut rng, &mut grid);
            // Requests move to nodes that were inside a run until now.
            for _ in 0..rng.pick(40) {
                loads.push(load(0, rng.pick(nodes), 0, 4, 1 + rng.below(20)));
            }
            for _ in 0..rng.pick(8) {
                if !loads.is_empty() {
                    loads.remove(rng.pick(loads.len()));
                }
            }
            for (id, load) in loads.iter_mut().enumerate() {
                load.id = id;
            }
            let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
            let result = plan.allocate(&grid, &allocator, &loads, &Serial);
            assert_eq!(result, expected, "seed {seed} round {round}");
            plans += usize::from(!loads.is_empty());
            cuts += result
                .loads
                .iter()
                .filter(|l| matches!(l.wait, Wait::Link(_)))
                .count();
            charged += usize::from(result.store_in.iter().any(|&p| p > 0));
        }
        plans -= allocator.0.load(Ordering::Relaxed);
    }
    assert!(plans > 2000, "the folded plan must do the work: {plans}");
    assert!(cuts > 2000, "bottlenecks inside runs must show up: {cuts}");
    assert!(charged > 200, "stores must charge: {charged}");
}
