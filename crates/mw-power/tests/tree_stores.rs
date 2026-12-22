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

// 储能挂了附加端口时仍走分级计划，每个字段都与通用求解器一致。
#[test]
fn multi_port_batteries_keep_the_tree_plan() {
    let (mut grid, loads) = site();
    grid.add_store_port(0, port(150, 0, 4, 10));
    grid.add_store_port(0, port(3, 0, 4, 11));
    let counting = Counting::default();
    let mut plan = ScheduledFlow::default();
    for step in 0..30 {
        for i in 0..80 {
            let dark = (10..20).contains(&step) && i % 4 != 0;
            grid.set_free_output(i, if dark { 0 } else { 6 });
        }
        let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
        let actual = plan.allocate(&grid, &counting, &loads, &Serial);
        assert_eq!(actual, expected, "step {step}");
        grid.advance(&actual, 50);
    }
    assert_eq!(counting.0.load(Ordering::Relaxed), 0);
}

// 随机森林：端口宽度很小让整台限额常常见底，线缆很细让回滚常常发生。
#[test]
fn random_forests_with_shared_batteries_match_the_full_solver() {
    let counting = Counting::default();
    for seed in 0..1500u64 {
        let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |n: u64| {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            r % n
        };
        let nodes = 66 + next(80) as usize;
        let links: Vec<_> = (1..nodes)
            .filter_map(|i| {
                let parent = i - 1 - next(3.min(i as u64)) as usize;
                (next(20) != 0).then(|| cable(i, parent, 0, 1 + next(40)))
            })
            .collect();
        let sources: Vec<_> = (0..64 + next(16))
            .map(|i| {
                let node = next(nodes as u64) as usize;
                free(node, 0, 4, i as u32, next(3) as u8, 1 + next(5))
            })
            .collect();
        let mode = |free: bool| {
            if free {
                ChargeMode::FreeOnly
            } else {
                ChargeMode::Any
            }
        };
        let batteries = 1 + next(4) as usize;
        let stores: Vec<_> = (0..batteries)
            .map(|k| {
                let node = next(nodes as u64) as usize;
                let mut b = store(node, 0, 1, 1 + next(3), 0, mode(next(2) == 0));
                b.port.seq = 1000 + k as u32;
                b.priority = next(4) as u8;
                b
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes,
            links,
            sources,
            stores,
        });
        for k in 0..batteries {
            for p in 0..next(4) {
                let node = next(nodes as u64) as usize;
                let width = 1 + next(3) as u8;
                grid.add_store_port(k, port(node, 0, width, 2000 + (k as u32) * 8 + p as u32));
            }
            let held = next(3000);
            grid.set_stored(k, held);
        }
        for i in 0..grid.spec().sources.len() {
            grid.set_free_output(i, next(6));
        }
        let loads: Vec<_> = (0..20 + next(200))
            .map(|i| {
                let node = next(nodes as u64) as usize;
                load(i as usize, node, 0, 4, 1 + next(60))
            })
            .collect();
        let mut plan = ScheduledFlow::default();
        for step in 0..3 {
            let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
            let actual = plan.allocate(&grid, &counting, &loads, &Serial);
            assert_eq!(actual, expected, "seed {seed} step {step}");
            grid.advance(&actual, 1 + next(900));
        }
    }
}

// Issue 2048: a trunk deeper than 1024 keeps the plan, on a small thread stack,
// and still matches the full solver with a saturated cable in the middle.
#[test]
fn deep_trunks_keep_the_tree_plan() {
    const TEETH: usize = 20_000;
    let test = || {
        let (mut links, mut loads) = (Vec::new(), Vec::new());
        for i in 0..TEETH {
            if i > 0 {
                let capacity = if i == TEETH / 2 { 12 } else { 1 << 30 };
                links.push(cable(i, i - 1, 0, capacity));
            }
            links.push(cable(TEETH + i, i, 0, 9));
        }
        // Enough far loads that per-request search runs out of its budget.
        for i in (0..40).chain(TEETH - 600..TEETH) {
            loads.push(load(i, TEETH + i, 0, 4, 4));
        }
        let sources: Vec<_> = (0..80)
            .map(|k| free((k % 2) * (TEETH - 1), 0, 4, k as u32, 1, 3))
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: 2 * TEETH,
            links,
            sources,
            stores: vec![],
        });
        for i in 0..80 {
            grid.set_free_output(i, 3);
        }
        let counting = Counting::default();
        let actual = ScheduledFlow::default().allocate(&grid, &counting, &loads, &Serial);
        assert_eq!(
            actual,
            FlowAllocator.allocate(&grid.allocation_input(&loads))
        );
        assert_eq!(counting.0.load(Ordering::Relaxed), 0);
    };
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}
