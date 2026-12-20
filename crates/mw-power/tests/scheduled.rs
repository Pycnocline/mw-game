//! Check every flow field, including global wait arbitration and charging.
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Reverse(AtomicUsize);

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            self.0.fetch_add(1, Ordering::Relaxed);
            f(i * size, page);
        }
    }
}

fn powered(spec: GridSpec) -> Grid {
    let mut g = Grid::new(spec);
    for i in 0..g.spec().sources.len() {
        g.set_free_output(i, 1_000_000);
    }
    g
}

fn islands() -> Grid {
    powered(GridSpec {
        nodes: 2050,
        sources: (0..2048)
            .map(|i| free(i, 1, 1, i as u32, (i % 5) as u8, 25))
            .collect(),
        links: vec![cable(0, 2048, 1, 12)],
        stores: vec![store(2048, 1, 1, 1, 1, ChargeMode::Any)],
    })
}

fn compare(known: &mut ScheduledFlow, grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let expected = FlowAllocator.allocate(&grid.allocation_input(loads));
    let result = known.allocate(grid, &FlowAllocator, loads, &Reverse::default());
    assert_eq!(result, expected);
    result
}

#[test]
fn singleton_pages_leave_dense_links_and_charging_in_place() {
    let mut g = islands();
    let mut known = ScheduledFlow::default();
    let mut loads: Vec<_> = (0..2048).map(|i| load(3000 - i, i, 1, 1, 10)).collect();
    loads[10] = load(88, 2048, 1, 1, 8);
    loads[11] = load(88, usize::MAX, 1, 1, 8);
    loads[12] = load(70, 2049, 1, 1, 8);
    let jobs = Reverse::default();
    let small = &loads[..2047];
    let inline = known.allocate(&g, &FlowAllocator, small, &jobs);
    assert_eq!(inline, FlowAllocator.allocate(&g.allocation_input(small)));
    assert_eq!(jobs.0.load(Ordering::Relaxed), 0);
    let a = known.allocate(&g, &FlowAllocator, &loads, &jobs);
    assert_eq!(a, FlowAllocator.allocate(&g.allocation_input(&loads)));
    assert!(jobs.0.load(Ordering::Relaxed) > 1);
    assert_eq!(a.link_used, [12]);
    assert_eq!(a.store_in, [4]);
    g.advance(&a, 11);
    compare(&mut known, &g, &loads);
    g.retire_source(47);
    g.set_source_node(512, 513);
    g.set_store_node(0, 512);
    g.set_network(2050, vec![cable(1, 2048, 1, 6)]);
    compare(&mut known, &g, &loads);
    g.set_source_node(1000, 0);
    g.set_store_node(0, 2048);
    g.set_free_output(10, 0);
    compare(&mut known, &g, &loads);
    compare(&mut known, &g, &[]);
}

#[test]
fn reused_plan_handles_duplicate_ports_and_remote_failure_priority() {
    let mut plan = ScheduledFlow::default();
    let mut grid = islands();
    let a = load(2, 1, 1, 1, 12);
    let mut b = a;
    b.port.width = 2;
    assert_eq!(compare(&mut plan, &grid, &[a, b]).source_out[1], 24);
    assert_eq!(
        compare(&mut plan, &grid, &[a, b, b]).loads[2].wait,
        Wait::PortLimit
    );
    grid.set_free_output(1, 9);
    let mut blocked = load(4, 2048, 1, 1, 15);
    assert_eq!(
        compare(&mut plan, &grid, &[a, blocked]).loads[1].wait,
        Wait::NoPath
    );
    for i in 1..grid.spec().sources.len() {
        grid.set_free_output(i, 0);
    }
    assert_eq!(
        compare(&mut plan, &grid, &[blocked]).loads[0].wait,
        Wait::Link(0)
    );
    grid.set_free_output(0, 9);
    blocked.demand = 11;
    assert_eq!(
        compare(&mut plan, &grid, &[blocked]).loads[0].wait,
        Wait::SourceShort
    );
}

#[test]
fn bus_cut_rewinds_partial_batches_across_tied_sources_and_checks_page_boundaries() {
    let mut plan = ScheduledFlow::default();
    let mut g = powered(GridSpec {
        nodes: 1,
        sources: vec![
            free(0, 7, 1, 1, 3, 1),
            free(0, 7, 1, 3, 1, 7021),
            free(0, 7, 1, 2, 3, 2),
        ],
        ..GridSpec::default()
    });
    let mut loads: Vec<_> = (0..2051).map(|i| load(i, 0, 7, 1, 7)).collect();
    let pool = Reverse::default();
    let out = plan.allocate(&g, &FlowAllocator, &loads, &pool);
    assert!(pool.0.load(Ordering::Relaxed) > 1);
    assert_eq!(out, FlowAllocator.allocate(&g.allocation_input(&loads)));
    assert_eq!(out.source_out, [0, 7021, 0]);
    for left in 0..19 {
        g.set_free_output(1, 512 * 7 + left);
        compare(&mut plan, &g, &loads);
    }
    loads[512].port = loads[511].port;
    loads[512].port.width = 0;
    loads[512].id = loads[2048].id;
    compare(&mut plan, &g, &loads);
    loads[2048].port.node = usize::MAX;
    loads[511].demand = 0;
    compare(&mut plan, &g, &loads);
}

#[test]
fn one_shared_star_respects_branch_cuts_and_request_order() {
    let mut g = powered(GridSpec {
        nodes: 9,
        sources: vec![free(0, 7, 1, 1, 0, 7000)],
        links: (1..9).map(|i| cable(0, i, 7, (i as u64) * 280)).collect(),
        stores: vec![],
    });
    let mut loads: Vec<_> = (0..4096).map(|i| load(i, 1 + i % 8, 7, 1, 7)).collect();
    let pool = Reverse::default();
    let mut plan = ScheduledFlow::default();
    let a = plan.allocate(&g, &FlowAllocator, &loads, &pool);
    assert!(pool.0.load(Ordering::Relaxed) > 1);
    assert_eq!(a, FlowAllocator.allocate(&g.allocation_input(&loads)));
    g.set_free_output(0, 6998);
    compare(&mut plan, &g, &loads);
    loads.swap(0, 3000);
    compare(&mut plan, &g, &loads);
}

#[test]
fn cloned_grids_diverge_at_the_first_variable_input_change() {
    let mut source = free(0, 1, 1, 1, 0, 20);
    source.kind = SourceKind::Fuel;
    let mut a = Grid::new(GridSpec {
        nodes: 2,
        sources: vec![source, free(1, 1, 1, 2, 0, 10)],
        ..GridSpec::default()
    });
    a.add_fuel(0, 60);
    let token = a.supply_token();
    let mut b = a.clone();
    let flow = a.dispatch(&[load(0, 0, 1, 1, 20)]);
    b.advance(&flow, 2);
    assert!(token.ptr_eq(&b.supply_token()));
    b.advance(&flow, 1);
    assert!(!token.ptr_eq(&b.supply_token()));
    assert!(token.ptr_eq(&a.supply_token()));
    let second = b.supply_token();
    b.add_fuel(0, 50);
    assert!(!second.ptr_eq(&b.supply_token()));
    a.set_free_output(1, 3);
    assert!(!token.ptr_eq(&a.supply_token()));
    let last = a.supply_token();
    a.set_free_output(1, 3);
    a.add_fuel(0, 40);
    assert!(last.ptr_eq(&a.supply_token()));
}

#[test]
fn shared_grid_compaction_preserves_irregular_residuals() {
    let mut seed = 1439_u64;
    let mut draw = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % n
    };
    let mut plan = ScheduledFlow::default();
    for _ in 0..96 {
        let mut spec = GridSpec {
            nodes: 300,
            sources: (0..290)
                .map(|i| free(i, 1, 2, i as u32, draw(3) as u8, 28))
                .collect(),
            ..Default::default()
        };
        for _ in 0..26 {
            spec.links.push(cable(
                280 + draw(20),
                280 + draw(20),
                draw(3) as u8,
                draw(20) as u64,
            ));
        }
        for _ in 0..3 {
            spec.stores
                .push(store(280 + draw(20), 1, 1, 1, 1, ChargeMode::Any));
        }
        let mut g = powered(spec);
        for i in 0..3 {
            g.set_stored(i, draw(500) as u64);
        }
        let mut loads: Vec<_> = (0..280).map(|i| load(i, i, 1, 1, 15)).collect();
        for _ in 0..10 {
            loads.insert(
                draw(280),
                load(draw(3), 280 + draw(20), 1, 1, draw(21) as u64),
            );
        }
        compare(&mut plan, &g, &loads);
    }
}

#[test]
fn ordinary_window_permission_does_not_authorize_replacing_custom_strategy() {
    struct Custom;
    impl Allocator for Custom {
        fn supports_flow_windows(&self) -> bool {
            true
        }
        fn allocate(&self, input: &AllocInput) -> Allocation {
            assert_eq!(input.spec.sources.len(), 2048);
            assert_eq!(input.loads.len(), 2048);
            Allocation::default()
        }
    }
    let loads: Vec<_> = (0..2048).map(|i| load(i, i, 1, 1, 1)).collect();
    let result =
        ScheduledFlow::default().allocate(&islands(), &Custom, &loads, &Reverse::default());
    assert_eq!(result, Allocation::default());
}

#[test]
fn mixed_start_priority_handles_descending_and_repeated_ports() {
    let mut plan = ScheduledFlow::default();
    let mut grid = powered(GridSpec {
        nodes: 4,
        sources: vec![free(0, 7, 1, 0, 1, 10_000)],
        links: (1..=3).map(|i| cable(0, i, 7, 3000)).collect(),
        stores: vec![],
    });
    let mut loads: Vec<_> = (0..1500)
        .rev()
        .map(|i| {
            let mut l = load(i, i % 3 + 1, 7, 1, 5);
            l.port.seq = (i % 9) as u32;
            l
        })
        .collect();
    for supply in [0, 1, 2731, 7500, 10_000] {
        grid.set_free_output(0, supply);
        compare(&mut plan, &grid, &loads);
    }
    loads[1000].port.width = 0;
    compare(&mut plan, &grid, &loads);
    loads[1000].port.node = usize::MAX;
    compare(&mut plan, &grid, &loads);
}
