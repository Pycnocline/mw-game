//! 物理域测试。夹具 [`Host`] 用 `mw_world` 的世界与注册表实现只读视图。

mod bodies;
mod codec;
mod domain;
mod falling;
mod far;
mod flood;
mod leaves;
mod notice;
mod parity;
mod schedule;
mod sim_freeze;

use crate::cells::bp;
use crate::{PhysicsRead, Pos, Proposed};
use mw_world::{
    coord, BlockAccess, BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Coord, FluidSpec,
    Registry, World, AIR,
};

pub(super) const STONE: BlockId = BlockId(1);

pub(super) struct Host {
    pub(super) world: World,
    pub(super) reg: Registry,
    pub(super) sand: BlockId,
    pub(super) flower: BlockId,
    pub(super) water: u8,
}

impl PhysicsRead for Host {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(bp(pos))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }

    fn chunk_blocks(&self, chunk: Pos) -> Option<Vec<BlockId>> {
        let at = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.world.chunk(at).map(|c| c.palette().to_vec())
    }
}

impl Host {
    /// 石头地面在 y = -1 以下，上面是空气，水平 3×3 个区块。
    pub(super) fn new() -> Self {
        Self::at(0)
    }

    /// 同样的场景整个挪到 `x = z = off`（须是区块边长的整数倍）。
    pub(super) fn at(off: Coord) -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let mut sand = BlockDef::solid("base:sand", 2);
        sand.falling = true;
        let sand = reg.register(sand).unwrap();
        let mut flower = BlockDef::solid("base:flower", 3);
        flower.solid = false;
        flower.opaque = false;
        flower.needs_support = true;
        let flower = reg.register(flower).unwrap();
        let water = reg
            .register_fluid(FluidSpec {
                name: "base:water".into(),
                texture: 10,
                class: mw_world::FluidClass::Water,
                max_flow: 7,
                tick_interval: 2,
                infinite: true,
                translucent: true,
                emission: 0,
                light_filter: 1,
            })
            .unwrap();
        let mut world = World::new();
        for z in -1..=1 {
            for x in -1..=1 {
                let c = off.div_euclid(16);
                let (x, z) = (c + coord(x), c + coord(z));
                world.insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(STONE));
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::default());
            }
        }
        Self {
            world,
            reg,
            sand,
            flower,
            water,
        }
    }

    pub(super) fn source(&self) -> BlockId {
        self.reg.fluid_block(self.water, 8).unwrap()
    }

    pub(super) fn put(&mut self, pos: Pos, id: BlockId) {
        self.world.set_block(bp(pos), id);
    }

    pub(super) fn get(&self, pos: Pos) -> BlockId {
        self.world.block(bp(pos)).unwrap()
    }

    /// 宿主提交拟议的写入。
    pub(super) fn apply(&mut self, p: &Proposed) {
        for (pos, id) in &p.sets {
            self.put(*pos, *id);
        }
    }

    /// 区域内的方块，按 y、z、x 顺序。
    pub(super) fn snapshot(&self, r: i32) -> Vec<BlockId> {
        let mut v = Vec::new();
        for y in -1..8 {
            for z in -r..=r {
                for x in -r..=r {
                    v.push(self.get([coord(x), y, coord(z)]));
                }
            }
        }
        v
    }
}

pub(super) fn air() -> BlockId {
    AIR
}
