#![cfg(feature = "factory")]
//! 单向管：没有箭头时这条管线不通；给出箭头后货只沿箭头方向走，反向箭头让远端箱成为源头。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 2)
}

struct Fx {
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

impl Fx {
    fn settle(&mut self) {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        self.cont.on_events(&self.world, &events);
        let d = self
            .ind
            .apply_with_pipes(&self.world, &mut self.cond, &mut self.cont, &events);
        assert!(d.is_empty());
    }
    fn count(&mut self, at: BlockPos, item: u32) -> u32 {
        let c = self.cont.chest_at(&self.world, at).unwrap();
        let n = c.read().unwrap().count_of(item);
        n
    }
    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }
}

/// 两只箱子 (0) 与 (4)，中间 (1) 管、(2) 单向管、(3) 管。
fn build() -> (Fx, u32) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, "base:chest"),
        (1, "base:pipe_t0"),
        (2, "base:pipe_check"),
        (3, "base:pipe_t0"),
        (4, "base:chest"),
    ] {
        world.set_block(p(x), reg.lookup(name).unwrap());
    }
    let dust = ind.items().id("copper_dust").unwrap().0;
    let mut fx = Fx {
        world,
        ind,
        cond,
        cont,
    };
    fx.settle();
    let chest = fx.cont.chest_at(&fx.world, p(0)).unwrap();
    chest.write().unwrap().give(Stack {
        item: dust,
        count: 8,
    });
    (fx, dust)
}

#[test]
fn a_check_pipe_stays_closed_until_it_has_an_arrow() {
    let (mut fx, dust) = build();
    fx.run(20);
    assert_eq!(fx.count(p(4), dust), 0, "没有箭头不通");
    assert_eq!(fx.count(p(0), dust), 8);
    assert!(fx.cond.set_arrow(&fx.world, p(2), p(3)));
    fx.settle();
    fx.run(20);
    assert_eq!(fx.count(p(4), dust), 8, "箭头朝向终点箱，货全部送到");
}

#[test]
fn an_arrow_against_the_run_makes_the_far_chest_the_source() {
    let (mut fx, dust) = build();
    assert!(fx.cond.set_arrow(&fx.world, p(2), p(1)));
    fx.settle();
    fx.run(20);
    assert_eq!(fx.count(p(4), dust), 0, "箭头朝向近端箱，货不会流向远端箱");
    assert_eq!(fx.count(p(0), dust), 8, "远端箱是空的，近端箱的货原地不动");
}
