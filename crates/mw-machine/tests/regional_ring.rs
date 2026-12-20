//! 多源环网经过真实宿主和电缆编辑接口，逐步对比不使用窗口的逐事件分配。
mod common;
use common::{stamp, ORE, PLATE};
use mw_machine::{Factory, Inventory, Machine, OrderSelector, Plant};
use mw_power::{
    AllocInput, Allocation, Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor,
    Port, Source, SourceKind,
};
use std::sync::Arc;

const N: usize = 1057;
const NODES: usize = 8;
const POWER: u64 = N as u64 * 20;
const PERIOD: u64 = 11;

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

// 不声明任何专用路径支持，直接按逐负载残量搜索核对出力、线路和授权。
struct Serial;
impl Allocator for Serial {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}

fn factory(strategy: Box<dyn Allocator>, mixed: bool) -> Factory {
    let terminal = |node, seq| Port {
        node,
        seq,
        tier: 7,
        width: 2,
    };
    let sources = [0, 2, 5].map(|node| Source {
        port: terminal(node, 0),
        priority: if node == 2 { 0 } else { 1 },
        kind: SourceKind::Free,
        max_output: POWER,
    });
    let mut grid = Grid::new(GridSpec {
        nodes: NODES,
        links: (0..NODES)
            .map(|a| Link {
                a,
                b: (a + 1) % NODES,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: 2 * POWER,
            })
            .collect(),
        sources: sources.to_vec(),
        stores: vec![],
    });
    // 两处区域交界均从一台机器的整批需求中间穿过。
    grid.set_free_output(0, 7_003);
    grid.set_free_output(1, 8_007);
    grid.set_free_output(2, POWER - 15_010);
    let mut plant = Plant::new(grid, strategy);
    for id in 0..N {
        let mut m = Machine::new(
            7,
            1,
            terminal(id * NODES / N, id as u32 + 1),
            Inventory::new(30_000),
            Inventory::new(30_000),
        );
        m.input.insert(ORE, 30_000);
        let mut r = stamp();
        r.modes[0].duration_ms = if mixed && id % 3 == 0 { 17 } else { PERIOD };
        m.set_order(r, 300, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

struct Pair {
    plain: Factory,
    fast: Factory,
    orders: Arc<OrderSelector>,
}

impl Pair {
    fn new(mixed: bool) -> Self {
        Self {
            plain: factory(Box::new(Serial), mixed),
            fast: factory(Box::new(FlowAllocator), mixed),
            orders: Arc::new(|_, _| None),
        }
    }

    fn both(&mut self) -> [&mut Plant; 2] {
        [&mut self.plain.plant, &mut self.fast.plant]
    }

    fn advance(&mut self, t: u64) {
        self.plain.tick_with_orders(t, &*self.orders).unwrap();
        self.fast
            .tick_indexed(t, &Reverse, &self.orders, |_| {})
            .unwrap();
        let [a, b] = self.both();
        assert_eq!(b.now_ms(), t);
        assert_eq!(b.flows(), a.flows(), "flows at {t}");
        assert_eq!(
            b.production_snapshot(ORE, PLATE),
            a.production_snapshot(ORE, PLATE)
        );
        for id in 0..N {
            assert_eq!(*b.machine(id), *a.machine(id), "machine {id} at {t}");
        }
    }

    fn check_reuse(&self) {
        let stats = self.fast.plant.district_stats().unwrap();
        assert!(stats.rewired);
        assert_eq!((stats.regions, stats.touched), (3, 0));
    }
}

#[test]
fn cable_edits_keep_grants_at_completion_and_with_no_time_elapsed() {
    let mut pair = Pair::new(false);
    pair.advance(0);
    let initial = pair.fast.plant.district_stats().unwrap();
    assert_eq!((initial.regions, initial.touched), (3, 3));
    assert!(!initial.rewired);
    let mut now = 0;
    for i in [4, 1, 7, 0, 6, 2, 3, 5] {
        let removed = pair.both().map(|p| p.remove_cable(i).unwrap());
        pair.advance(now);
        pair.check_reuse();
        now += PERIOD;
        pair.advance(now);
        for (plant, link) in pair.both().into_iter().zip(removed) {
            plant.insert_cable(i, link).unwrap();
        }
        pair.advance(now);
        pair.check_reuse();
    }
}

#[test]
fn mixed_completion_order_uses_normal_dispatch() {
    let mut pair = Pair::new(true);
    for t in [0, 11, 17, 22, 34] {
        pair.advance(t);
        assert!(pair.fast.plant.district_stats().is_none());
    }
}

#[test]
fn lost_supply_falls_back_without_losing_production() {
    let mut pair = Pair::new(false);
    pair.advance(17);
    assert!(pair.fast.plant.district_stats().is_some());
    for plant in pair.both() {
        plant.grid_mut().set_free_output(0, 3_003);
    }
    pair.advance(17);
    assert!(pair.fast.plant.district_stats().is_none());
    pair.advance(44);
}

#[test]
fn different_link_at_the_same_slot_does_not_reuse_the_old_ring() {
    let mut pair = Pair::new(false);
    pair.advance(31);
    assert!(pair.fast.plant.district_stats().is_some());
    for plant in pair.both() {
        let mut link = plant.remove_cable(2).unwrap();
        link.b = 6;
        plant.insert_cable(2, link).unwrap();
    }
    pair.advance(31);
    assert!(pair.fast.plant.district_stats().is_none());
    pair.advance(33);
}

#[test]
fn generation_moves_between_regions_before_the_next_live_edit() {
    let mut pair = Pair::new(false);
    pair.advance(7);
    let original = pair.fast.plant.flows().source_out.clone();
    for p in pair.both() {
        p.grid_mut().set_free_output(0, 8_003);
        p.grid_mut().set_free_output(1, 7_007);
    }
    pair.advance(7);
    let stats = pair.fast.plant.district_stats().unwrap();
    assert!(!stats.rewired);
    assert_eq!(stats.touched, 3);
    assert_ne!(original, pair.fast.plant.flows().source_out);

    // 编辑和推进在同一次结算中生效，跨过多个完工点。
    let removed = pair.both().map(|p| p.remove_cable(5).unwrap());
    pair.advance(55);
    pair.check_reuse();
    for (plant, link) in pair.both().into_iter().zip(removed) {
        plant.insert_cable(5, link).unwrap();
    }
    pair.advance(69);
    pair.check_reuse();
}
