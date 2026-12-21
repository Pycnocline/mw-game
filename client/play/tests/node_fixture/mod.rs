//! 传输节点测试共用的世界：源箱、节点、三格管和三个目的地箱。
#![allow(dead_code)]

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub struct Fx {
    pub reg: Registry,
    pub world: World,
    pub ind: Industry,
    pub cond: Conduits,
    pub cont: Containers,
}

pub fn z(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

/// 源箱 (0,1,1)、节点 (1,1,1)、管 x=2..4，目的地箱 D1 (2,1,0)、D2 (3,1,0)、D3 (5,1,1)。
pub fn build() -> Fx {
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
        (z(0, 1), "base:chest"),
        (z(1, 1), "base:transfer_node"),
        (z(2, 1), "base:pipe_t0"),
        (z(3, 1), "base:pipe_t0"),
        (z(4, 1), "base:pipe_t0"),
        (z(2, 0), "base:chest"),
        (z(3, 0), "base:chest"),
        (z(5, 1), "base:chest"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(pos, id);
    }
    fx.settle();
    fx
}

impl Fx {
    pub fn settle(&mut self) {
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

    pub fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    pub fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 10.0) as u32 {
            self.ind.tick(0.1);
        }
    }

    pub fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, z(0, 1)).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    pub fn count(&mut self, pos: BlockPos, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, pos).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    pub fn at_dests(&mut self, item: u32) -> [u32; 3] {
        [
            self.count(z(2, 0), item),
            self.count(z(3, 0), item),
            self.count(z(5, 1), item),
        ]
    }
}
