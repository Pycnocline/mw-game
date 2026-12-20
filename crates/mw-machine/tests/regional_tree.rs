//! 经工厂入口对照逐事件分配，验证跨页、跨供电区的在制优先序和设备等待原因。
mod common;
use common::{source, stamp, ORE, PLATE};
use mw_machine::{Factory, Inventory, Machine, OrderSelector, Plant};
use mw_power::{
    AllocInput, Allocation, Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor,
    Port, Wait,
};
use std::sync::Arc;

const COUNT: usize = 1057;
const FULL: u64 = COUNT as u64 * 20;

struct Reverse;
impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            f(i * size, page);
        }
    }
}

struct Serial;
impl Allocator for Serial {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}

fn build(capacity: u64, closed_port: bool, allocator: Box<dyn Allocator>) -> Factory {
    let terminal = |node, seq, width| Port {
        node,
        seq,
        tier: 7,
        width,
    };
    let mut supply = source(FULL);
    supply.port = terminal(0, 0, 2);
    let mut grid = Grid::new(GridSpec {
        nodes: 7,
        sources: vec![supply],
        stores: vec![],
        links: (1..=6)
            .map(|b| Link {
                a: (b - 1) / 2,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: if b == 1 { capacity } else { FULL },
            })
            .collect(),
    });
    grid.set_free_output(0, FULL);
    let mut plant = Plant::new(grid, allocator);
    for id in 0..COUNT {
        // 相邻编号在两区之间交错，每个工作页和每个完工相位都跨区。
        let node = [3, 5, 4, 6][id % 4];
        let width = u8::from(!closed_port || id != 5);
        let mut m = Machine::new(
            7,
            1,
            terminal(node, 1 + id as u32, width),
            Inventory::new(30_000),
            Inventory::new(30_000),
        );
        m.input.insert(ORE, 30_000);
        let mut recipe = stamp();
        recipe.modes[0].duration_ms = [11, 17, 23][id % 3];
        m.set_order(recipe, 300, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

struct Pair {
    plain: Factory,
    fast: Factory,
    policy: Arc<OrderSelector>,
}

impl Pair {
    fn new(capacity: u64, closed_port: bool) -> Self {
        Self {
            plain: build(capacity, closed_port, Box::new(Serial)),
            fast: build(capacity, closed_port, Box::new(FlowAllocator)),
            policy: Arc::new(|_, _| None),
        }
    }

    fn both(&mut self) -> [&mut Plant; 2] {
        [&mut self.plain.plant, &mut self.fast.plant]
    }

    fn power(&mut self, amount: u64) {
        for p in self.both() {
            p.grid_mut().set_free_output(0, amount);
        }
    }

    fn step(&mut self, now: u64) {
        self.plain.tick_with_orders(now, &*self.policy).unwrap();
        self.fast
            .tick_indexed(now, &Reverse, &self.policy, |_| {})
            .unwrap();
        let [plain, fast] = self.both();
        assert_eq!(fast.now_ms(), now);
        assert_eq!(
            fast.flows().source_out,
            plain.flows().source_out,
            "source at {now}"
        );
        assert_eq!(
            fast.flows().link_used,
            plain.flows().link_used,
            "links at {now}"
        );
        assert_eq!(fast.flows().loads.len(), plain.flows().loads.len());
        let mismatch = fast
            .flows()
            .loads
            .iter()
            .zip(&plain.flows().loads)
            .find(|(x, y)| x != y);

        assert_eq!(
            fast.production_snapshot(ORE, PLATE),
            plain.production_snapshot(ORE, PLATE)
        );
        // Machine 的逐字段相等包含 last_wait，存档快照不含此字段。
        for id in 0..COUNT {
            assert_eq!(
                *fast.machine(id),
                *plain.machine(id),
                "machine {id} at {now}"
            );
        }
        assert!(mismatch.is_none(), "first mismatch at {now}: {mismatch:?}");
    }

    fn regions(&self) {
        let stats = self.fast.plant.district_stats().expect("resident tree");
        assert_eq!(stats.regions, 2);
        assert!(!stats.rewired);
    }
}

#[test]
fn local_overload_skips_denied_devices_and_preserves_each_wait_reason() {
    let mut pair = Pair::new(27, true);
    pair.step(0);
    pair.regions();
    let flows = pair.fast.plant.flows();
    assert_eq!(flows.link_used[0], 20);
    assert_eq!(flows.loads[2].wait, Wait::Link(0));
    assert_eq!(flows.loads[3].granted, 20);
    assert_eq!(flows.loads[5].wait, Wait::PortLimit);
    for (t, power) in [
        (0, FULL),
        (5, FULL),
        (11, FULL),
        (17, 0),
        (17, 97),
        (23, FULL),
        (55, 1809),
        (71, FULL),
    ] {
        pair.power(power);
        pair.step(t);
        pair.regions();
    }
}

#[test]
fn source_shortage_moves_budget_to_running_batches_before_early_restarts() {
    let mut pair = Pair::new(FULL, false);
    pair.step(5);
    pair.power(507 * 20 + 7);
    pair.step(5);
    pair.regions();
    assert_eq!(pair.fast.plant.flows().loads[507].wait, Wait::SourceShort);
    pair.step(11);
    // 编号 0 刚好完工，未获续批。跨页的 507 号在制批次先恢复供电。
    assert!(pair.fast.plant.machine_state(0).batches.is_empty());
    pair.step(12);
    assert_eq!(pair.fast.plant.machine_state(507).energy_used, 6 * 20);
    for (t, power) in [(17, 0), (19, 1_003), (34, FULL), (52, 7700), (57, FULL)] {
        pair.power(power);
        pair.step(t);
        pair.regions();
    }
}

#[test]
fn local_constraint_and_prefix_only_grants_can_alternate() {
    let mut pair = Pair::new(27, false);
    for (t, power) in [
        (0, FULL),
        (5, 40),
        (11, 0),
        (11, FULL),
        (23, 20),
        (32, FULL),
    ] {
        pair.power(power);
        pair.step(t);
        pair.regions();
        let blocked = pair
            .fast
            .plant
            .flows()
            .loads
            .iter()
            .any(|r| matches!(r.wait, Wait::Link(_)));
        assert_eq!(blocked, power == FULL);
    }
}

#[test]
fn replacement_at_the_same_index_invalidates_parent_and_capacity() {
    let mut pair = Pair::new(FULL, false);
    pair.step(19);
    pair.regions();
    for plant in pair.both() {
        let mut cable = plant.remove_cable(2).unwrap();
        cable.a = 2;
        cable.capacity = 27;
        plant.insert_cable(2, cable).unwrap();
    }
    pair.step(19);
    assert!(pair.fast.plant.district_stats().is_none());
    assert_eq!(pair.fast.plant.flows().link_used[2], 20);
    pair.step(54);
}

#[test]
fn stable_prefix_crosses_completions_and_exits_at_the_same_instant() {
    let mut pair = Pair::new(FULL, false);
    pair.power(507 * 20 + 7);
    for t in [0, 1, 11, 17, 23, 187, 506, 759] {
        pair.step(t);
        pair.regions();
        assert!(pair.fast.plant.can_defer_step(800));
    }
    for (t, k) in [
        (759, 256),
        (759, 287),
        (780, 287),
        (805, 1010),
        (820, 11),
        (835, 0),
        (870, 1024),
        (900, 1025),
        (1100, 1025),
        (1100, 760),
        (1400, 760),
        (1400, 1057),
    ] {
        pair.power(k * 20);
        pair.step(t);
        if k == 256 {
            assert!(!pair.fast.plant.can_defer_step(50));
        }
        pair.regions();
    }
}

#[test]
fn simultaneous_completions_can_break_an_entirely_powered_page() {
    let mut pair = Pair::new(FULL, false);
    pair.step(0);
    // 满供时尾部也在制。降到整页额度后，页内刚完工的设备必须让电给后页在制。
    pair.power(512 * 20);
    pair.step(5);
    pair.step(11);
    assert!(pair.fast.plant.machine_state(0).batches.is_empty());
    assert_eq!(pair.fast.plant.machine_state(512).energy_used, 0);
    pair.step(12);
    assert_eq!(pair.fast.plant.machine_state(512).energy_used, 20);
    for (time, slots) in [
        (12, 513),
        (23, 513),
        (23, 767),
        (56, 768),
        (76, 257),
        (100, 1057),
    ] {
        pair.power(slots * 20);
        pair.step(time);
        pair.regions();
    }
}
