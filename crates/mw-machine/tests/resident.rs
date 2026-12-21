//! 在可驻留的星形电网上，逐帧对照逐事件工厂。核账期间不能获取可写端口。
mod common;
mod eligibility;
use common::*;
use mw_machine::{Factory, Inventory, Machine, OrderSelector, Plant, ProductionRow};
use mw_power::*;
use std::sync::Arc;

const N: usize = 1057;
const FULL: Power = N as u64 * 20;
const BRANCHES: usize = 11;

struct Reverse;

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        rows: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, page) in rows.chunks_mut(page_size).enumerate().rev() {
            f(i * page_size, page);
        }
    }
}

fn factory(stock: u32, allocator: Box<dyn Allocator>) -> Factory {
    let terminal = |id: usize, node| Port {
        node,
        tier: 7,
        width: 1,
        seq: id as u32,
    };
    let mut grid = Grid::new(GridSpec {
        nodes: BRANCHES + 1,
        links: (1..=BRANCHES)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: 2_001,
            })
            .collect(),
        sources: vec![Source {
            port: terminal(0, 0),
            ..source(FULL)
        }],
        stores: vec![],
    });
    grid.set_free_output(0, FULL);
    let mut plant = Plant::new(grid, allocator);
    for id in 0..N {
        let mut m = Machine::new(
            7,
            1,
            terminal(id + 1, 1 + id % BRANCHES),
            Inventory::new(stock),
            Inventory::new(stock),
        );
        m.input.insert(ORE, stock);
        let mut r = stamp();
        r.modes[0].duration_ms = [11, 17, 23][id % 3];
        m.set_order(r, u64::from(stock / 100), 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

struct Pair {
    reference: Factory,
    resident: Factory,
    policy: Arc<OrderSelector>,
    rows: Vec<ProductionRow>,
}

impl Pair {
    fn new(stock: u32) -> Self {
        Self {
            reference: factory(stock, Box::new(FlowAllocator)),
            resident: factory(stock, Box::new(FlowAllocator)),
            policy: Arc::new(|_, _| None),
            rows: Vec::new(),
        }
    }

    fn both(&mut self) -> [&mut Plant; 2] {
        [&mut self.reference.plant, &mut self.resident.plant]
    }

    fn advance(&mut self, t: u64) {
        let result = self.reference.tick_with_orders(t, &*self.policy);
        assert_eq!(
            self.resident
                .tick_indexed(t, &Reverse, &self.policy, |_| {}),
            result
        );
        result.unwrap();
        assert_eq!(self.resident.plant.now_ms(), t);
        assert_eq!(
            self.resident.plant.flows(),
            self.reference.plant.flows(),
            "at {t}"
        );
    }

    fn check(&mut self) {
        let a = &self.reference.plant;
        let b = &self.resident.plant;
        for (input, output) in [(ORE, PLATE), (ORE, DUST), (STONE, PLATE), (STONE, DUST)] {
            let old = (self.rows.len(), self.rows.as_ptr());
            b.read_production_into(input, output, &Reverse, &mut self.rows);
            assert_eq!(self.rows, a.production_snapshot(input, output).as_ref());
            if self.rows.len() == N && old.0 == N {
                assert_eq!(self.rows.as_ptr(), old.1);
            }
        }
        let expected = a.production_snapshot(ORE, PLATE);
        assert_eq!(
            b.production_snapshot_parallel(ORE, PLATE, &Reverse, 37),
            expected
        );
        assert_eq!(b.production_snapshot(ORE, PLATE), expected);

        for row in expected.iter() {
            let id = row.id;
            assert_eq!(*b.machine(id), *a.machine(id), "id {id} at {}", a.now_ms());
        }
    }
}

#[test]
fn varying_supply_keeps_priority_across_pages_with_and_without_readers() {
    let mut pair = Pair::new(30_000);
    pair.advance(0);
    assert!(pair.resident.plant.can_defer_step(1));
    let mut seed = 200u64;
    let mut t = 0;
    for i in 0..35 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let (power, dt) = match i % 10 {
            0 => (FULL, 11),
            1 => (0, 0),
            2 => (0, 37),
            3 => (20 * 256, 12),
            4 => (FULL, 91),
            _ => (seed % FULL, (seed >> 24) % 21),
        };
        for p in pair.both() {
            p.grid_mut().set_free_output(0, power);
        }
        t += dt;
        pair.advance(t);
        assert!(pair.resident.plant.can_defer_step(0), "at {t}");
        if i % 5 == 4 {
            let [a, b] = pair.both();
            for id in [0, 31, 32, 255, 256, 1024, N - 1] {
                assert_eq!(a.machine_state(id), b.machine_state(id));
            }
            pair.check();
        }
    }
}

#[test]
fn edits_and_exposed_handles_see_latest_progress_and_do_not_lose_writes() {
    let mut pair = Pair::new(10_000);
    pair.advance(81);
    assert!(pair.resident.plant.can_defer_step(1));
    for p in pair.both() {
        p.machine_mut(255).input.insert(STONE, 1);
        p.set_machine_node(258, 4);
    }
    pair.advance(96);
    pair.check();
    pair.advance(110);
    assert!(pair.resident.plant.can_defer_step(1));
    for p in pair.both() {
        let link = p.remove_cable(2).unwrap();
        p.insert_cable(4, link).unwrap();
    }
    pair.advance(153);
    pair.check();
    let mut pair = Pair::new(10_000);
    pair.advance(45);
    let [a, b] = pair
        .both()
        .map(|p| p.machine_handle(256).unwrap().upgrade().unwrap());
    assert_eq!(a.read().unwrap().capture(), b.read().unwrap().capture());
    for handle in [&a, &b] {
        handle.write().unwrap().cancel_order();
    }
    assert!(!pair.resident.plant.can_defer_step(1));
    pair.check();
    pair.advance(59);
    pair.check();
    assert_eq!(a.read().unwrap().capture(), b.read().unwrap().capture());
}

#[test]
fn inventory_bound_and_removal_flush_unobserved_pages() {
    let mut pair = Pair::new(300);
    pair.advance(32);
    assert!(!pair.resident.plant.can_defer_step(1));
    pair.advance(33);
    pair.check();
    pair.advance(69);
    pair.check();
    assert_eq!(pair.resident.plant.machine(0).output.count(PLATE), 300);

    let mut pair = Pair::new(30_000);
    pair.advance(82);
    pair.check();
    pair.advance(192);
    let [a, b] = pair.both();
    assert_eq!(
        a.remove_machine(257).unwrap(),
        b.remove_machine(257).unwrap()
    );
    pair.advance(227);
    pair.check();
}

#[test]
fn interrupted_batches_on_entry_can_switch_back_to_both_event_drivers() {
    let mut pair = Pair::new(30_000);
    for p in pair.both() {
        p.grid_mut().set_free_output(0, 20 * 513);
        p.advance_to(18).unwrap();
        p.grid_mut().set_free_output(0, 20 * 257);
    }
    pair.advance(29);
    assert!(pair.resident.plant.can_defer_step(0));
    pair.check();
    pair.advance(71);
    for p in pair.both() {
        p.grid_mut().set_free_output(0, FULL);
    }
    pair.advance(104);
    let [a, b] = pair.both();
    a.advance_to(113).unwrap();
    b.advance_parallel(113, &Reverse, 41).unwrap();
    pair.check();
    pair.advance(133);
    assert!(pair.resident.plant.can_defer_step(1));
    for p in pair.both() {
        p.advance_to(141).unwrap();
    }
    pair.check();
}

#[test]
fn overflow_at_last_machine_does_not_advance_any_other_page() {
    let mut pair = Pair::new(30_000);
    for p in pair.both() {
        let mut state = p.machine_state(N - 1);
        state.energy_used = u64::MAX - 20 * 19;
        p.machine_mut(N - 1).restore(state);
    }
    pair.advance(18);
    assert!(pair.resident.plant.can_defer_step(0));
    let result = pair
        .resident
        .tick_indexed(20, &Reverse, &pair.policy, |_| {});
    assert_eq!(result, Err("machine energy counter exhausted"));
    assert_eq!(pair.resident.plant.now_ms(), 18);
    pair.check();
    pair.advance(19);
    pair.check();
}

#[test]
fn next_order_is_selected_at_the_last_completion_not_at_the_last_start() {
    let mut pair = Pair::new(300);
    for p in pair.both() {
        p.machine_mut(0).input.insert(STONE, 100);
    }
    pair.policy = Arc::new(|_, m| {
        (m.input.count(STONE) == 100).then(|| {
            let mut next = stamp();
            next.id = 2;
            next.inputs = vec![(STONE, 100)];
            next.outputs = vec![(DUST, 10)];
            next.modes[0].duration_ms = 7;
            (next, 1)
        })
    });
    pair.advance(22);
    assert!(pair.resident.plant.can_defer_step(10));
    assert_eq!(pair.resident.plant.machine(0).input.count(STONE), 100);
    pair.advance(33);
    pair.check();
    assert_eq!(pair.resident.plant.machine(0).input.count(STONE), 0);
    pair.advance(40);
    pair.check();
    assert_eq!(pair.resident.plant.machine(0).output.count(DUST), 10);
}
