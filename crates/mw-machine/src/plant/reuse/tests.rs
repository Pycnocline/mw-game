//! Count actual allocator invocations and compare complete flows with uncached dispatch.
use super::Plant;
use mw_power::{
    AllocInput, Allocation, Allocator, ChargeMode, FlowAllocator, Grid, GridSpec, Link, LinkKind,
    LoadReq, Port, PowerClient, Source, SourceKind, Store,
};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

struct Counted {
    calls: Arc<AtomicUsize>,
    reuse: bool,
}

impl Allocator for Counted {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.calls.fetch_add(1, Relaxed);
        FlowAllocator.allocate(input)
    }

    fn supports_flow_windows(&self) -> bool {
        self.reuse
    }
}

struct Probe {
    plant: Plant,
    calls: Arc<AtomicUsize>,
}

impl Probe {
    fn new(grid: Grid, reuse: bool) -> Self {
        let calls = Arc::new(AtomicUsize::new(0));
        let allocator = Counted {
            calls: calls.clone(),
            reuse,
        };
        Self {
            plant: Plant::new(grid, Box::new(allocator)),
            calls,
        }
    }

    #[track_caller]
    fn check(&mut self, loads: &[LoadReq], calls: usize) -> Allocation {
        let expected = self.plant.grid().dispatch(loads);
        let result = self.plant.dispatch(loads).as_ref().clone();
        assert_eq!(result, expected);
        assert_eq!(self.calls.load(Relaxed), calls);
        result
    }
}

fn port(node: usize) -> Port {
    Port {
        node,
        tier: 1,
        width: 1,
        seq: node as u32,
    }
}

fn cable(b: usize) -> Link {
    Link {
        a: 0,
        b,
        kind: LinkKind::Cable { rated_tier: 1 },
        capacity: 30,
    }
}

fn load(id: usize) -> LoadReq {
    LoadReq {
        id,
        port: port(1),
        min_tier: 1,
        demand: 20,
    }
}

fn grid() -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: 3,
        links: vec![cable(1)],
        sources: vec![Source {
            port: port(0),
            kind: SourceKind::Fuel,
            priority: 1,
            max_output: 30,
        }],
        stores: vec![],
    });
    grid.add_fuel(0, 70);
    grid
}

#[test]
fn same_size_rewire_and_grid_exchange_cannot_replay_a_stale_route() {
    let mut p = Probe::new(grid(), true);
    let loads = [load(0)];
    assert_eq!(p.check(&loads, 1).link_used, [20]);
    p.check(&loads, 1);
    p.plant.grid_mut().set_network(3, vec![cable(2)]);
    assert_eq!(p.check(&loads, 2).loads[0].granted, 0);
    p.check(&loads, 2);
    let mut other = Plant::new(grid(), Box::new(FlowAllocator));
    p.plant.exchange_grid(&mut other);
    assert_eq!(p.check(&loads, 3).link_used, [20]);
    p.plant.exchange_grid(&mut other);
    assert_eq!(p.check(&loads, 4).loads[0].granted, 0);
}

#[test]
fn store_room_and_discharge_both_change_the_decision() {
    let mut g = grid();
    g.add_store(Store {
        port: port(0),
        capacity: 10,
        leak: 0,
        charge: ChargeMode::Any,
        priority: 2,
        shared: None,
    });
    let mut p = Probe::new(g, true);
    let loads = [load(0)];
    assert_eq!(p.check(&loads, 1).store_in, [10]);
    p.plant.grid_mut().set_stored(0, 9);
    assert_eq!(p.check(&loads, 2).store_in, [1]);
    p.check(&loads, 2);
    p.plant.grid_mut().set_stored(0, 10);
    let full = p.check(&loads, 3);
    assert_eq!(full.store_in, [0]);
    p.plant.grid_mut().advance(&full, 3);
    assert_eq!(p.check(&loads, 4).store_out, [10]);
    p.plant.grid_mut().set_stored(0, 9);
    assert_eq!(p.check(&loads, 5).loads[0].granted, 0);
}

#[test]
fn source_priority_and_load_order_are_part_of_the_key() {
    let with_priority = |priority| {
        let mut g = grid();
        g.add_source(Source {
            priority,
            ..g.spec().sources[0]
        });
        g.add_fuel(1, 70);
        g
    };
    let mut p = Probe::new(with_priority(2), true);
    let mut other = Plant::new(with_priority(0), Box::new(FlowAllocator));
    let mut loads = [load(0), load(1)];
    assert_eq!(p.check(&loads, 1).source_out, [20, 0]);
    p.plant.exchange_grid(&mut other);
    assert_eq!(p.check(&loads, 2).source_out, [0, 20]);
    loads.swap(0, 1);
    let allocation = p.check(&loads, 3);
    assert_eq!(allocation.loads[0].id, 1);
    assert_eq!(allocation.loads[0].granted, 20);
    assert_eq!(allocation.loads[1].granted, 0);
    p.check(&loads, 3);
    loads[0].demand = 10;
    assert_eq!(p.check(&loads, 4).loads[1].granted, 20);
}

#[test]
fn empty_requests_reuse_until_supply_or_layout_changes_and_opted_out_allocators_never_do() {
    // 空闲电网仍会给电池充电，存量、余量或接线一变就要重新配电。
    let mut g = grid();
    g.add_store(Store {
        port: port(0),
        capacity: 40,
        leak: 0,
        charge: ChargeMode::Any,
        priority: 2,
        shared: None,
    });
    let mut p = Probe::new(g, true);
    assert_eq!(p.check(&[], 1).store_in, [30]);
    p.check(&[], 1);
    p.plant.grid_mut().set_stored(0, 35);
    assert_eq!(p.check(&[], 2).store_in, [5]);
    p.plant.grid_mut().take_fuel(0);
    assert_eq!(p.check(&[], 3).store_in, [0]);
    p.check(&[], 3);
    p.plant.grid_mut().set_network(3, vec![cable(2)]);
    p.check(&[], 4);
    p.check(&[load(0)], 5);
    p.check(&[], 6);
    let mut external = Probe::new(grid(), false);
    external.check(&[load(0)], 1);
    external.check(&[load(0)], 2);
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<(u64, u64)>>>);

impl PowerClient for Recorder {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        vec![load(0)]
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        Some(now + 1)
    }

    fn step(&mut self, now: u64, granted: &[u64]) {
        self.0.lock().unwrap().push((now, granted[0]));
    }
}

#[test]
fn fuel_below_output_limit_expires_the_grant_without_skipping_client_events() {
    let run = |reuse| {
        let mut p = Probe::new(grid(), reuse);
        let recorder = Recorder::default();
        p.plant.add_client(Box::new(recorder.clone()));
        p.plant.advance_to(5).unwrap();
        let steps = recorder.0.lock().unwrap().clone();
        assert_eq!(p.calls.load(Relaxed), if reuse { 2 } else { 6 });
        (steps, p.plant.grid().fuel(0), p.plant.flows().clone())
    };
    // Fuel drops 70 -> 50 -> 30 under the same limit; at 10 the next batch cannot run.
    let result = run(true);
    assert_eq!(result, run(false));
    assert_eq!(
        result.0,
        [(0, 20), (1, 20), (2, 20), (3, 0), (4, 0), (5, 0)]
    );
    assert_eq!(result.1, 10);
}
