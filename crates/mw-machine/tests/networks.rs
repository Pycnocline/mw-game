//! Check ordering and isolation with a scheduler that always visits the last page first.

mod common;
use common::*;
use mw_machine::*;
use mw_power::*;
use mw_world::{BlockPos, Coord};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, RwLock, Weak};

#[derive(Default)]
struct Reverse {
    depth: AtomicUsize,
    nested: AtomicBool,
}

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        if self.depth.fetch_add(1, Relaxed) > 0 {
            self.nested.store(true, Relaxed);
        }
        for (index, page) in data.chunks_mut(page_size).enumerate().rev() {
            f(index * page_size, page);
        }
        self.depth.fetch_sub(1, Relaxed);
    }
}

fn base(powered: usize, allocator: impl Allocator + 'static) -> Plant {
    let watts = powered as u64 * 20;
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        links: vec![Link {
            a: 0,
            b: 1,
            kind: LinkKind::Cable { rated_tier: 3 },
            capacity: 2_000,
        }],
        sources: vec![source(watts)],
        ..Default::default()
    });
    grid.set_free_output(0, watts);
    Plant::new(grid, Box::new(allocator))
}

fn press(id: usize, period: u64) -> Machine {
    let mut m = machine(3, 1, id as u32, 100_000);
    m.set_node(1);
    m.input.insert(ORE, 100_000);
    let mut recipe = stamp();
    recipe.modes[0].duration_ms = period;
    m.set_order(recipe, 50, 0).unwrap();
    m
}

fn network(count: usize, powered: usize, period: u64) -> Plant {
    let mut p = base(powered, FlowAllocator);
    for i in 0..count {
        p.add_machine(press(i, period));
    }
    p
}

fn same(a: &Plant, b: &Plant) {
    assert_eq!(a.now_ms(), b.now_ms());
    assert_eq!(a.flows(), b.flows());
    assert_eq!(a.next_machine_id(), b.next_machine_id());
    for i in 0..a.next_machine_id() {
        assert_eq!(*a.machine(i), *b.machine(i));
    }
}

#[test]
fn heterogeneous_networks_share_the_executor_and_preserve_result_order() {
    let make = || [network(3, 0, 1), network(43, 37, 97), network(2, 2, 313)];
    let (mut reference, mut actual) = (make(), make());
    let pool = Reverse::default();
    for (target, size) in [(17, 4), (1700, 23), (5100, 1)] {
        pool.nested.store(false, Relaxed);
        let outcomes = Plant::advance_networks(&mut actual, target, &pool, size);
        assert!(pool.nested.load(Relaxed));
        assert_eq!(outcomes.len(), reference.len());
        for ((a, b), outcome) in reference.iter_mut().zip(&actual).zip(outcomes) {
            a.advance_to(target).unwrap();
            same(a, b);
            let stats = outcome.unwrap();
            assert_eq!(stats.fallback_solves, 0);
            if target == 1700 {
                assert_eq!(stats.dense_steps, u64::from(b.next_machine_id() != 3));
            }
        }
    }
}

#[test]
fn invalid_arguments_reject_all_before_first_start() {
    let pool = Reverse::default();
    let mut plants = [network(1, 1, 100), network(3, 2, 200)];
    plants[1].advance_parallel(200, &pool, 1).unwrap();
    for (target, size) in [(100, 2), (500, 0)] {
        let errors = Plant::advance_networks(&mut plants, target, &pool, size);
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(Result::is_err));
        assert_eq!(plants[0].now_ms(), 0);
        assert_eq!(plants[0].machine(0).input.count(ORE), 100_000);
        assert_eq!(plants[1].now_ms(), 200);
    }
    assert!(Plant::advance_networks(&mut [], 0, &pool, 1).is_empty());
}

#[test]
fn local_counter_failure_keeps_its_original_slot() {
    let mut bad = press(0, 15);
    let mut state = bad.capture();
    state.energy_used = u64::MAX;
    bad.restore(state);
    let mut limited = base(1, FlowAllocator);
    limited.add_machine(bad);
    let mut plants = [limited, network(8, 8, 100), network(2, 2, 200)];
    let results = Plant::advance_networks(&mut plants, 17, &Reverse::default(), 3);
    assert_eq!(results[0], Err("machine energy counter exhausted"));
    assert!(results[1..].iter().all(Result::is_ok));
    assert_eq!(plants[0].now_ms(), 0);
    assert_eq!(plants[0].machine(0).input.count(ORE), 100_000);
    assert_eq!(plants[2].machine(0).energy_used(), 340);
}

struct Cancel(Weak<RwLock<Machine>>);

impl PowerClient for Cancel {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        vec![]
    }
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }
    fn step(&mut self, _: u64, _: &[Power]) {
        self.0.upgrade().unwrap().write().unwrap().cancel_order();
    }
}

#[test]
fn client_with_a_handle_into_a_later_network_settles_first() {
    let mut plants = [network(1, 1, 20), network(1, 1, 20), network(1, 1, 20)];
    let handle = plants[2].machine_handle(0).unwrap();
    plants[0].add_client(Box::new(Cancel(handle)));
    let results = Plant::advance_networks(&mut plants, 40, &Reverse::default(), 1);
    assert_eq!(results[0].unwrap().fallback_solves, 1);
    assert_eq!(results[2].unwrap().fallback_solves, 1);
    assert_eq!(plants[1].machine(0).output.count(PLATE), 200);
    assert_eq!(plants[2].machine(0).input.count(ORE), 100_000);
}

struct Stock(u32);

impl SourceGate for Stock {
    fn draw(&mut self, _: BlockPos, _: FluidId, wanted: u32) -> u32 {
        let actual = wanted.min(self.0);
        self.0 -= actual;
        actual
    }
}

#[test]
fn shared_gate_and_tank_observe_input_order() {
    let gate: Gate = Arc::new(RwLock::new(Stock(15)));
    let mut plants = [base(1, FlowAllocator), base(1, FlowAllocator)];
    for (i, p) in plants.iter_mut().enumerate() {
        let mut m = press(i, 10).with_tanks(&[], &[20]);
        m.set_gate(gate.clone(), BlockPos::new(i as Coord, 0, 0));
        let mut recipe = stamp();
        recipe.modes[0].duration_ms = 10;
        recipe.fluids.outputs.push((1, 10));
        recipe.fluids.source = true;
        m.set_order(recipe, 1, 0).unwrap();
        p.add_machine(m);
    }
    let pool = Reverse::default();
    let results = Plant::advance_networks(&mut plants, 10, &pool, 1);
    assert!(results.iter().all(Result::is_ok));
    for (p, expected) in plants.iter().zip([10, 5]) {
        assert_eq!(p.machine(0).tanks_out[0].read().unwrap().amount(), expected);
    }

    let mut m = press(0, 10).with_tanks(&[10], &[]);
    let mut recipe = stamp();
    recipe.fluids.inputs.push((1, 10));
    assert_eq!(m.tanks_in[0].write().unwrap().fill(1, 10).unwrap(), 10);
    m.set_order(recipe, 1, 0).unwrap();
    let mut plants = [base(1, FlowAllocator), base(1, FlowAllocator)];
    for p in &mut plants {
        p.add_machine(m.clone());
    }
    let results = Plant::advance_networks(&mut plants, 10, &pool, 1);
    assert!(results.iter().all(Result::is_ok));
    assert_eq!(plants[0].machine(0).energy_used(), 200);
    assert_eq!(plants[1].machine(0).energy_used(), 0);
}

struct Local;

impl Allocator for Local {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
    fn supports_flow_windows(&self) -> bool {
        true
    }
}

#[test]
fn window_support_alone_does_not_allow_cross_network_concurrency() {
    let mut local = base(1, Local);
    local.add_machine(press(0, 20));
    let mut plants = [network(3, 3, 20), local, network(1, 1, 20)];
    let pool = Reverse::default();
    let results = Plant::advance_networks(&mut plants, 40, &pool, 1);
    assert!(results.iter().all(Result::is_ok));
    assert!(!pool.nested.load(Relaxed));
}
