#![cfg(feature = "factory")]
//! 小型动力机：贴在抽取管旁，接上电网才每秒抽一包；断电停，接回来继续。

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

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 箱子、抽取管、两格管、箱子，沿 x 排开；抽取管上方可放驱动件。
fn build() -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    ind.tick(150.0); // 日出后才有光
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
    for (x, name) in [
        (0, "base:chest"),
        (1, "base:pipe_extractor"),
        (2, "base:pipe_t0"),
        (3, "base:pipe_t0"),
        (4, "base:chest"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(at(x), id);
    }
    fx.settle();
    fx
}

fn above(x: i32) -> BlockPos {
    BlockPos::new(x, 2, 1)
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

    fn place(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(pos, id);
        self.settle();
    }

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, at(0)).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn count(&mut self, x: i32, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, at(x)).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }
}

fn wire(fx: &mut Fx) {
    fx.place(above(1), "base:small_driver");
    fx.place(BlockPos::new(1, 2, 2), "base:cable_t2");
    fx.place(BlockPos::new(1, 2, 3), "base:solar_panel_t2");
}

#[test]
fn a_small_driver_on_the_grid_pulls_a_packet_each_second() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 40);
    wire(&mut fx);
    fx.run(20);
    let moved = fx.count(4, dust);
    assert!(moved >= 40, "接电后持续抽取，实际 {moved}");
    assert_eq!(
        fx.count(0, dust) + moved + fx.ind.pipes().in_transit(),
        40,
        "每批货只归属一处"
    );
}

#[test]
fn a_small_driver_with_no_grid_pulls_nothing() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 40);
    fx.place(above(1), "base:small_driver");
    fx.run(20);
    assert_eq!(fx.count(0, dust), 40);
    assert_eq!(fx.count(4, dust), 0);
}

#[test]
fn cutting_the_cable_stops_the_driver_and_restoring_it_resumes() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 200);
    wire(&mut fx);
    fx.run(10);
    let before = fx.count(4, dust);
    assert!(before > 0);
    fx.world.set_block(BlockPos::new(1, 2, 2), AIR);
    fx.settle();
    fx.run(10); // 在途的货先到
    let parked = fx.count(4, dust);
    fx.run(20);
    assert_eq!(fx.count(4, dust), parked, "断电后不再抽");
    fx.place(BlockPos::new(1, 2, 2), "base:cable_t2");
    fx.run(20);
    assert!(fx.count(4, dust) > parked, "接回电缆后继续抽");
}
