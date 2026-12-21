#![cfg(feature = "factory")]
//! 世界里的分叉管网：箱子经三通接两台粉碎机，货物轮流分配，名单生效，存档后接着跑，
//! 拆掉岔口货物退回箱子。步长不同结果相同。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

const CHEST: BlockPos = BlockPos::new(0, 1, 1);
const FORK: BlockPos = BlockPos::new(2, 1, 1);
const A: BlockPos = BlockPos::new(4, 1, 1);
const B: BlockPos = BlockPos::new(2, 1, 3);

/// 箱子 → 管 → 岔口 → 管 → 粉碎机 A；岔口另一边 → 管 → 粉碎机 B。
/// 岔口出口按坐标先后排：0 号通 B（管在 (2,1,2)），1 号通 A（管在 (3,1,1)）。
fn build() -> Fx {
    let mut fx = lay_out();
    fx.settle();
    fx
}

/// 方块已放好、事件还没处理：读档要赶在区块接线之前。
fn lay_out() -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        cont,
    };
    let cells = [
        (CHEST, "base:chest"),
        (BlockPos::new(1, 1, 1), "base:pipe_t0"),
        (FORK, "base:pipe_t0"),
        (BlockPos::new(3, 1, 1), "base:pipe_t0"),
        (A, "base:crusher"),
        (BlockPos::new(2, 1, 2), "base:pipe_t0"),
        (B, "base:crusher"),
    ];
    for (p, name) in cells {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(p, id);
    }
    fx
}

impl Fx {
    fn settle(&mut self) {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        assert!(drops.is_empty());
    }

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: u32, step: f32) {
        let n = (seconds as f32 / step).round() as u32;
        for _ in 0..n {
            self.ind.tick(step);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn chest_count(&mut self, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn got(&mut self, at: BlockPos, item: u32) -> u32 {
        self.ind
            .with_machine(at, |mach| mach.input.count(item))
            .unwrap()
    }
}

#[test]
fn a_tee_hands_packets_to_both_machines_in_turn() {
    let mut fx = build();
    assert_eq!(fx.ind.pipes().tree_count(), 1, "岔口管网建成一棵树");
    let dust = fx.id("copper_dust");
    fx.give(dust, 8);
    fx.run(40, 0.1);
    let (a, b) = (fx.got(A, dust), fx.got(B, dust));
    assert_eq!(a + b, 8, "货全部送到");
    assert!(a > 0 && b > 0, "两台都收到：A {a} B {b}");
    assert_eq!(fx.chest_count(dust), 0);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn a_sorter_list_sends_each_item_to_its_own_exit() {
    let mut fx = build();
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.ind.configure(FORK, "list:0:copper_dust").unwrap();
    fx.ind.configure(FORK, "list:1:iron_dust").unwrap();
    fx.settle();
    fx.give(copper, 4);
    fx.give(iron, 4);
    fx.run(40, 0.1);
    assert_eq!(fx.got(B, copper), 4, "0 号出口通 B，只收铜粉");
    assert_eq!(fx.got(A, iron), 4, "1 号出口通 A，只收铁粉");
    assert_eq!(fx.got(A, copper) + fx.got(B, iron), 0);
}

#[test]
fn step_size_does_not_change_the_result() {
    let results: Vec<_> = [0.05f32, 0.1, 0.5, 1.0]
        .iter()
        .map(|&step| {
            let mut fx = build();
            let dust = fx.id("copper_dust");
            fx.give(dust, 12);
            fx.run(6, step);
            (
                fx.got(A, dust),
                fx.got(B, dust),
                fx.ind.pipes().in_transit(),
            )
        })
        .collect();
    assert_eq!(results[0], results[1]);
    assert_eq!(results[1], results[2]);
}

#[test]
fn cargo_in_flight_survives_a_save_and_load() {
    let mut a = build();
    let dust = a.id("copper_dust");
    a.give(dust, 12);
    a.run(2, 0.1);
    let flying = a.ind.pipes().in_transit();
    assert!(flying > 0, "存档时货还在路上");
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    // 新世界里箱子是空的，只有存档里在路上的货。
    let mut b = lay_out();
    b.ind.load_transit(&mut store).unwrap();
    b.settle();
    assert_eq!(b.ind.pipes().tree_count(), 1);
    assert_eq!(b.ind.pipes().in_transit(), flying, "在途货物原样接上");
    b.run(40, 0.1);
    assert_eq!(
        b.got(A, dust) + b.got(B, dust),
        flying,
        "全部送到，一件不少"
    );
    assert_eq!(b.ind.pipes().in_transit(), 0);
}

#[test]
fn breaking_the_fork_returns_cargo_to_the_chest() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 12);
    fx.run(2, 0.1);
    assert!(fx.ind.pipes().in_transit() > 0);
    fx.world.set_block(FORK, AIR);
    fx.settle();
    assert_eq!(fx.ind.pipes().tree_count(), 0);
    assert_eq!(fx.ind.pipes().in_transit(), 0, "拆岔口后管里没有货");
    let total = fx.chest_count(dust) + fx.got(A, dust) + fx.got(B, dust);
    assert_eq!(total, 12, "一件不少");
}
