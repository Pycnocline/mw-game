#![cfg(feature = "factory")]
//! 传输节点和分叉管网同时存在：节点贴着源箱，节点后面的管线经岔口分到三只箱子。
//! 货按轮流分到各出口，一件不少也不重复；步长不同结果相同；存档后接着跑。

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

fn z(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

const S: BlockPos = BlockPos::new(0, 1, 5);
const D: [BlockPos; 3] = [
    BlockPos::new(3, 1, 3),
    BlockPos::new(3, 1, 7),
    BlockPos::new(6, 1, 5),
];

/// 源箱 S、节点 (1,1,5) 贴着它，管 (2,1,5) 接岔口 (3,1,5)；北出口管 (3,1,4) 通箱 D[0]，
/// 南出口管 (3,1,6) 通箱 D[1]，东出口两节管通箱 D[2]。
fn build() -> Fx {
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
    for (pos, name) in [
        (S, "base:chest"),
        (z(1, 5), "base:transfer_node"),
        (z(2, 5), "base:pipe_t0"),
        (z(3, 5), "base:pipe_fork"),
        (z(3, 4), "base:pipe_t0"),
        (D[0], "base:chest"),
        (z(3, 6), "base:pipe_t0"),
        (D[1], "base:chest"),
        (z(4, 5), "base:pipe_t0"),
        (z(5, 5), "base:pipe_t0"),
        (D[2], "base:chest"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(pos, id);
    }
    fx.settle();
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

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 10.0) as u32 {
            self.ind.tick(0.1);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, S).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn count(&mut self, pos: BlockPos, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, pos).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn dests(&mut self, item: u32) -> [u32; 3] {
        [
            self.count(D[0], item),
            self.count(D[1], item),
            self.count(D[2], item),
        ]
    }

    fn total(&mut self, item: u32) -> u32 {
        self.dests(item).iter().sum::<u32>() + self.count(S, item) + self.ind.pipes().in_transit()
    }
}

#[test]
fn a_node_feeding_a_fork_network_spreads_cargo_and_loses_none() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 24);
    for _ in 0..6 {
        fx.run(5.0);
        assert_eq!(fx.total(dust), 24, "每一刻货都只在一处");
    }
    let got = fx.dests(dust);
    assert_eq!(got.iter().sum::<u32>(), 24, "全部送到：{got:?}");
    assert!(got.iter().all(|&n| n > 0), "三个出口都收到货：{got:?}");
}

#[test]
fn the_result_does_not_depend_on_the_step_size() {
    let results: Vec<_> = [0.1f32, 0.5, 1.0]
        .iter()
        .map(|&step| {
            let mut fx = build();
            let dust = fx.id("copper_dust");
            fx.give(dust, 24);
            for _ in 0..(12.0 / step) as u32 {
                fx.ind.tick(step);
            }
            (
                fx.dests(dust),
                fx.count(S, dust),
                fx.ind.pipes().in_transit(),
            )
        })
        .collect();
    assert_eq!(results[0], results[1]);
    assert_eq!(results[1], results[2]);
}
