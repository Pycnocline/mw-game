//! Long plain cable runs are folded into one edge. Every answer, including which
//! cable gets the blame, must still match the per-request search on the full grid.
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

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn pick(&mut self, n: usize) -> usize {
        self.below(n as u64) as usize
    }
}

/// A forest whose nodes mostly continue the last run, with shuffled node numbers
/// and link order and few distinct capacities, so equal bottlenecks are common.
fn forest(rng: &mut Rng) -> Grid {
    let nodes = 220 + rng.pick(200);
    let mut name: Vec<usize> = (0..nodes).collect();
    for i in (1..nodes).rev() {
        name.swap(i, rng.pick(i + 1));
    }
    let mut links = Vec::new();
    for at in 1..nodes {
        if rng.below(60) == 0 {
            continue;
        }
        let parent = match rng.below(8) {
            0 => rng.pick(at),
            _ => at - 1,
        };
        let capacity = match rng.below(12) {
            0 => 0,
            1 => Power::MAX,
            n => 6 + 6 * (n % 4),
        };
        let (a, b) = (name[at], name[parent]);
        let (a, b) = if rng.below(2) == 0 { (a, b) } else { (b, a) };
        let slot = rng.pick(links.len() + 1);
        links.insert(slot, cable(a, b, 0, capacity));
    }
    let sources = (0..64 + rng.pick(30))
        .map(|i| {
            let (node, priority) = (rng.pick(nodes), rng.below(3) as u8);
            let mut s = free(node, 0, 4, i as u32, priority, 3 + rng.below(12));
            if rng.below(3) == 0 {
                s.kind = SourceKind::Fuel;
            }
            s
        })
        .collect();
    let stores = (0..rng.pick(4))
        .map(|_| {
            let mode = [ChargeMode::Any, ChargeMode::FreeOnly][rng.pick(2)];
            store(rng.pick(nodes), 0, 4, 1 + rng.below(3), 0, mode)
        })
        .collect();
    Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    })
}

fn refill(rng: &mut Rng, grid: &mut Grid) {
    for i in 0..grid.spec().sources.len() {
        let on = rng.below(5) != 0;
        if grid.spec().sources[i].kind == SourceKind::Fuel {
            grid.add_fuel(i, if on { 50_000 } else { 0 });
        } else {
            grid.set_free_output(i, if on { 3 + rng.below(12) } else { 0 });
        }
    }
    for i in 0..grid.spec().stores.len() {
        let full = grid.spec().stores[i].capacity;
        grid.set_stored(i, rng.below(3) * full / 2);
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
