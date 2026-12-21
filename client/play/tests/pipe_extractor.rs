#![cfg(feature = "factory")]
//! 抽取管的动力：手摇柄右键抽一包，发条盒上满 20 圈每秒抽一包；没有动力不抽。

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

#[test]
fn an_extractor_with_no_drive_pulls_nothing() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 20);
    fx.run(30);
    assert_eq!(fx.count(0, dust), 20);
    assert_eq!(fx.count(4, dust), 0);
}

#[test]
fn each_click_on_the_hand_crank_sends_one_packet_and_clicks_in_the_same_instant_do_not_stack() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 20);
    fx.place(above(1), "base:hand_crank");
    assert!(fx.ind.usable(above(1)));
    assert!(fx.ind.use_block(above(1)));
    assert!(!fx.ind.use_block(above(1)), "入口还占着，同一刻再摇不出货");
    assert!(!fx.ind.use_block(above(1)));
    fx.run(10);
    assert_eq!(fx.count(4, dust), 4, "只发出首包");
    assert_eq!(fx.count(0, dust), 16);
    for _ in 0..2 {
        assert!(fx.ind.use_block(above(1)));
        fx.run(1);
    }
    fx.run(10);
    assert_eq!(fx.count(4, dust), 12, "之后每秒摇一次各发一包");
    assert_eq!(fx.count(0, dust), 8);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn a_wound_clockwork_box_pulls_a_packet_each_second_for_twenty_turns() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 120);
    fx.place(above(1), "base:clockwork_box");
    fx.run(5);
    assert_eq!(fx.count(4, dust), 0, "没上发条不动");
    assert!(fx.ind.use_block(above(1)));
    assert!(!fx.ind.use_block(above(1)), "已满 20 圈，再上没有效果");
    fx.run(40);
    assert_eq!(fx.count(4, dust), 80, "20 圈共抽 20 包 80 件");
    assert_eq!(fx.count(0, dust), 40);
    assert!(fx.ind.use_block(above(1)), "用完后可以再上");
}

#[test]
fn winding_and_remaining_turns_survive_a_save_and_a_pipe_rebuild() {
    let mut a = build();
    let dust = a.id("copper_dust");
    a.give(dust, 120);
    a.place(above(1), "base:clockwork_box");
    assert!(a.ind.use_block(above(1)));
    a.run(5);
    let mid = a.count(4, dust);
    assert!(mid > 0 && mid < 80);
    let id = a.reg.lookup("base:pipe_t0").unwrap();
    a.world.set_block(at(3), id);
    a.settle();
    a.run(40);
    assert_eq!(a.count(4, dust), 80, "重建线不丢发条圈数");
}

#[test]
fn the_drive_state_is_saved_and_read_back() {
    let mut a = build();
    let dust = a.id("copper_dust");
    a.give(dust, 120);
    a.place(above(1), "base:clockwork_box");
    assert!(a.ind.use_block(above(1)));
    a.run(3);
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.place(above(1), "base:clockwork_box");
    b.ind.load_transit(&mut store).unwrap();
    assert_eq!(
        a.ind.pipes().save_drives(),
        b.ind.pipes().save_drives(),
        "发条圈数和下次脉冲时间原样读回"
    );
}
