//! 管道卸载回归测试共用的现场夹具。
#![allow(dead_code)]

use mw_factory_host::Industry;
use mw_mod_logistics::site::{Conduits, Containers};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

pub const C0: ChunkPos = ChunkPos::new(0, 0, 0);
pub const C1: ChunkPos = ChunkPos::new(1, 0, 0);
pub const C2: ChunkPos = ChunkPos::new(2, 0, 0);
pub const STEAM: u32 = 16;

pub fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

pub fn reg() -> Registry {
    let mut r = Registry::new();
    mw_machine::register_machine_blocks(&mut r).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut r).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut r).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut r).unwrap();
    r.register(mw_world::BlockDef::solid("base:water", 0))
        .unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        r.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    r
}

pub fn empty_world(chunks: &[ChunkPos]) -> World {
    let mut w = World::new();
    for &c in chunks {
        w.insert_chunk(c, Chunk::filled(AIR));
    }
    w.drain_events();
    w
}

pub struct Rig {
    pub reg: Registry,
    pub world: World,
    pub ind: Industry,
    pub cond: Conduits,
    pub cont: Containers,
}

impl Rig {
    pub fn new(chunks: &[ChunkPos]) -> Self {
        let reg = reg();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) =
            mw_factory_host::FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let ind = state.industry;
        let cond = Conduits::new(&reg);
        let cont = Containers::new(&reg, 64);
        Self {
            reg,
            world: empty_world(chunks),
            ind,
            cond,
            cont,
        }
    }

    pub fn place(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(pos, id);
    }

    pub fn settle(&mut self) -> (u32, u32) {
        let events = self.world.drain_events();
        self.settle_events(&events)
    }

    pub fn settle_events(&mut self, events: &[WorldEvent]) -> (u32, u32) {
        self.cond.on_events(&self.world, events);
        let mut drops = self.cont.on_events(&self.world, events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            events,
        ));
        let items = drops
            .iter()
            .flat_map(|d| &d.items)
            .map(|x| x.1)
            .sum::<u32>();
        let fluids = drops
            .iter()
            .flat_map(|d| &d.fluids)
            .map(|x| x.1)
            .sum::<u32>();
        (items, fluids)
    }

    pub fn run(&mut self, seconds: u32, step_ms: u64) {
        let total = u64::from(seconds) * 1_000;
        let mut done = 0;
        while done < total {
            let dt = step_ms.min(total - done);
            self.ind.advance_shop(dt).unwrap();
            done += dt;
        }
    }

    pub fn tank_ml(&mut self, pos: BlockPos) -> u32 {
        self.cont
            .tanks()
            .tank_at(&self.world, pos)
            .map_or(0, |t| t.read().unwrap().amount())
    }

    pub fn machine_in_ml(&self, pos: BlockPos) -> u32 {
        let id = self.ind.shop.factory.machines.machine_at(pos).unwrap();
        self.ind.shop.factory.plant.machine(id).tanks_in[0]
            .read()
            .unwrap()
            .amount()
    }

    pub fn poke_far_chunk(&mut self) {
        self.world.insert_chunk(C2, Chunk::filled(AIR));
        self.place(at(34, 1), "base:pipe_t0");
        self.settle();
    }
}
