//! 调度网测试共用的世界：按清单放方块，箱子里放货，按秒推进。
#![allow(dead_code)]

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{register_machine_blocks, Dropped};
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub struct Fx {
    pub reg: Registry,
    pub world: World,
    pub ind: Industry,
    pub cond: Conduits,
    pub cont: Containers,
}

pub fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

/// 清单：位置与方块名。节点要贴着自己的容器，管把节点连起来。
pub fn build(blocks: &[(BlockPos, &str)]) -> Fx {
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
    for (pos, name) in blocks {
        fx.put(*pos, name);
    }
    fx.settle();
    fx
}

impl Fx {
    pub fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap_or_else(|| panic!("缺 {name}"));
        self.world.set_block(pos, id);
    }

    pub fn settle(&mut self) -> Vec<Dropped> {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops
    }

    pub fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    pub fn run(&mut self, seconds: f32) {
        self.run_step(seconds, 0.1);
    }

    pub fn run_step(&mut self, seconds: f32, dt: f32) {
        for _ in 0..(seconds / dt).round() as u32 {
            self.ind.tick(dt);
        }
    }

    pub fn conf(&mut self, cell: BlockPos, spec: &str) {
        self.ind
            .configure(cell, spec)
            .unwrap_or_else(|e| panic!("{spec}: {e}"));
    }

    pub fn give(&mut self, pos: BlockPos, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, pos).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    pub fn count(&mut self, pos: BlockPos, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, pos).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }
}
