//! Compare the online scheduler with the original ordered event driver.
use mw_world::{BlockPos, Coord};

mod common;
mod live {
    mod clients;
    mod ports;
    mod turns;
    mod wakeup;
}
use common::*;
use mw_machine::*;
use mw_power::*;
use std::sync::{Arc, RwLock};

struct Reverse;

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(page_size).enumerate().rev() {
            f(i * page_size, page);
        }
    }
}

fn factory(output: Power) -> Factory {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![source(output)],
        ..Default::default()
    });
    grid.set_free_output(0, output);
    Factory::new(Plant::new(grid, Box::new(FlowAllocator)))
}

fn same(a: &Factory, b: &Factory) {
    let (a, b) = (&a.plant, &b.plant);
    assert_eq!(a.now_ms(), b.now_ms());
    assert_eq!(a.flows(), b.flows());
    assert_eq!(a.grid().spec(), b.grid().spec());
    for i in 0..a.grid().spec().sources.len() {
        assert_eq!(a.grid().fuel(i), b.grid().fuel(i));
    }
    for i in 0..a.grid().spec().stores.len() {
        assert_eq!(a.grid().stored(i), b.grid().stored(i));
    }
    assert_eq!(a.next_machine_id(), b.next_machine_id());
    for id in 0..a.next_machine_id() {
        let exists = a.machine_handle(id).is_some();
        assert_eq!(exists, b.machine_handle(id).is_some());
        if exists {
            assert_eq!(
                *a.machine(id),
                *b.machine(id),
                "machine {id} at {}",
                a.now_ms()
            );
        }
    }
}

fn check(
    [reference, live]: &mut [Factory; 2],
    t: u64,
    orders: impl Fn(usize, &Machine) -> Option<(Recipe, u64)> + Sync,
) -> Result<(), &'static str> {
    let expected = reference.tick_with_orders(t, &orders);
    let got = live.tick_scheduled(t, &Reverse, &orders, |_| {});
    assert_eq!(got, expected);
    same(reference, live);
    got
}

#[test]
fn sparse_replacement_and_outage_preserve_progress_across_pages() {
    let mut pair = std::array::from_fn(|_| {
        let mut f = factory(140);
        for id in 0..540 {
            let mut m = machine(3, 3, id, 2_000);
            if [0, 255, 256, 257, 512, 539].contains(&id) {
                m.insert(ORE, 2_000);
            }
            f.plant.add_machine(m);
        }
        f.plant.remove_machine(1).unwrap();
        f
    });
    let policy = |id: usize, m: &Machine| {
        (m.input.count(ORE) >= 100).then(|| {
            let mut r = stamp();
            r.modes[0].duration_ms = 11 + id as u64 % 7;
            (r, 1)
        })
    };
    for t in [0, 5] {
        check(&mut pair, t, policy).unwrap();
    }
    for f in &mut pair {
        f.plant.grid_mut().set_free_output(0, 0);
    }
    for t in [5, 6, 12] {
        check(&mut pair, t, policy).unwrap();
    }
    assert_eq!(
        pair[1].plant.machine(539).capture().batches[0].progress_ms,
        5
    );
    for f in &mut pair {
        let old = f.plant.remove_machine(0).unwrap();
        assert_eq!(f.plant.add_machine(old), 540);
        f.plant.grid_mut().set_free_output(0, 140);
    }
    for t in [12, 16, 17, 18, 36, 89, 200] {
        check(&mut pair, t, policy).unwrap();
    }
    assert!(pair[1].plant.machine(540).output.count(PLATE) > 0);
    assert_eq!(
        check(&mut pair, 199, policy),
        Err("cannot move game time backwards")
    );
}

#[test]
fn last_partial_fuel_millisecond_uses_storage_then_pauses_until_refueled() {
    let mut pair = std::array::from_fn(|_| {
        let mut fuel = source(20);
        fuel.kind = SourceKind::Fuel;
        let mut grid = Grid::new(GridSpec {
            nodes: 1,
            sources: vec![fuel],
            stores: vec![Store {
                port: Port {
                    seq: 99,
                    ..fuel.port
                },
                capacity: 100,
                charge: ChargeMode::FreeOnly,
                priority: 2,
                leak: 0,
                shared: None,
            }],
            ..GridSpec::default()
        });
        grid.add_fuel(0, 105);
        grid.set_stored(0, 55);
        let mut f = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        let mut m = machine(3, 1, 0, 100);
        m.insert(ORE, 100);
        let mut r = stamp();
        r.modes[0].duration_ms = 10;
        m.set_order(r, 1, 0).unwrap();
        f.plant.add_machine(m);
        f
    });
    check(&mut pair, 5, |_, _| None).unwrap();
    assert_eq!(pair[1].plant.flows().source_out, [5]);
    assert_eq!(pair[1].plant.flows().store_out, [15]);
    check(&mut pair, 100, |_, _| None).unwrap();
    assert_eq!(pair[1].plant.machine(0).capture().batches[0].progress_ms, 8);
    for f in &mut pair {
        f.plant.grid_mut().add_fuel(0, 40);
    }
    check(&mut pair, 102, |_, _| None).unwrap();
    assert_eq!(pair[1].plant.machine(0).output.count(PLATE), 100);
    assert_eq!(pair[1].plant.grid().fuel(0), 0);
    assert_eq!(pair[1].plant.grid().stored(0), 0);
}

#[test]
fn last_page_counter_errors_precede_debits_and_allow_retry() {
    let mut pair = std::array::from_fn(|_| {
        let mut f = factory(40);
        for id in 0..=512 {
            let mut m = machine(3, 1, id, 100);
            if id == 0 || id == 512 {
                m.insert(ORE, 100);
                m.set_order(stamp(), 1, 0).unwrap();
            }
            f.plant.add_machine(m);
        }
        let mut state = f.plant.machine(512).capture();
        state.next_seq = u64::MAX;
        f.plant.machine_mut(512).restore(state);
        f
    });
    let manual = |_: usize, _: &Machine| None;
    assert_eq!(
        check(&mut pair, 1, manual),
        Err("machine sequence exhausted")
    );
    for f in &mut pair {
        assert_eq!(f.plant.now_ms(), 0);
        assert_eq!(f.plant.machine(0).input.count(ORE), 100);
        let mut state = f.plant.machine(512).capture();
        state.next_seq -= 1;
        state.energy_used = u64::MAX - 20;
        f.plant.machine_mut(512).restore(state);
    }
    check(&mut pair, 1, manual).unwrap();
    assert_eq!(
        check(&mut pair, 2, manual),
        Err("machine energy counter exhausted")
    );
    for f in &mut pair {
        assert_eq!(f.plant.now_ms(), 1);
        assert_eq!(f.plant.machine(0).energy_used(), 20);
        assert_eq!(f.plant.machine(512).energy_used(), u64::MAX);
        f.plant.grid_mut().set_free_output(0, 20);
    }
    check(&mut pair, 2, manual).unwrap();
    assert_eq!(pair[1].plant.machine(0).energy_used(), 40);
}

#[derive(Debug, PartialEq, Eq)]
struct Field {
    left: u32,
    draws: Vec<BlockPos>,
}

impl SourceGate for Field {
    fn draw(&mut self, pos: BlockPos, _: FluidId, wanted: u32) -> u32 {
        self.draws.push(pos);
        let taken = self.left.min(wanted);
        self.left -= taken;
        taken
    }
}

#[test]
fn shared_field_is_debited_in_machine_order_despite_reverse_pages() {
    let mut fields = Vec::new();
    let mut pair = std::array::from_fn(|_| {
        let mut f = factory(40);
        let field = Arc::new(RwLock::new(Field {
            left: 1_500,
            draws: vec![],
        }));
        for id in 0..=512 {
            let mut m = machine(3, 1, id, 100);
            if id == 0 || id == 512 {
                m = m.with_tanks(&[], &[2_000]);
                m.set_gate(field.clone(), BlockPos::new(id as Coord, 0, 0));
                let mut well = stamp();
                well.inputs.clear();
                well.fluids.source = true;
                well.fluids.outputs.push((1, 1_000));
                m.set_order(well, 1, 0).unwrap();
            }
            f.plant.add_machine(m);
        }
        fields.push(field);
        f
    });
    for t in [0, 1, 9_999, 10_000] {
        check(&mut pair, t, |_, _| None).unwrap();
        assert_eq!(*fields[0].read().unwrap(), *fields[1].read().unwrap());
    }
    assert_eq!(
        fields[1].read().unwrap().draws,
        [BlockPos::new(0, 0, 0), BlockPos::new(512, 0, 0)]
    );
    for (id, amount) in [(0, 1_000), (512, 500)] {
        assert_eq!(
            pair[1].plant.machine(id).capture().tanks_out,
            [Some((1, amount))]
        );
    }
}
