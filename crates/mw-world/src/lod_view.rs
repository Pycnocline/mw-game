//! 细区块与粗区块相邻时的接缝处理。
//!
//! 粗区块的表面比真实地形低的地方，细区块若按真实方块剔除边界面，就会在交界处留下洞。
//! 给细区块建网格时，用 [`CoarseView`] 把相邻的粗区块当作空气，细区块就会把朝向粗区块的
//! 边界侧面都画出来，盖住缝隙；多画的面被粗网格挡在后面，代价很小。
//!
//! 看得穿的方块例外：水、冰、玻璃多画的侧面会立在里面像一堵墙。它们用
//! [`BlockAccess::real_block`] 看清邻居到底是什么。

use crate::block::{BlockId, AIR};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos};
use crate::light_rows::LightRows;
use crate::world::{BlockAccess, Light};

/// 把指定区块当作空气的只读世界视图，光照照常转发。
pub struct CoarseView<'a> {
    world: &'a dyn BlockAccess,
    is_coarse: &'a dyn Fn(ChunkPos) -> bool,
}

impl<'a> CoarseView<'a> {
    /// `is_coarse(cp)` 为真的区块在方块查询里读作空气。
    pub fn new(world: &'a dyn BlockAccess, is_coarse: &'a dyn Fn(ChunkPos) -> bool) -> Self {
        CoarseView { world, is_coarse }
    }
}

impl BlockAccess for CoarseView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if (self.is_coarse)(pos.chunk()) {
            Some(AIR)
        } else {
            self.world.block(pos)
        }
    }

    fn real_block(&self, pos: BlockPos) -> Option<BlockId> {
        self.world.real_block(pos)
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.world.light(pos)
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        if (self.is_coarse)(pos) {
            None
        } else {
            self.world.chunk_ref(pos)
        }
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.world.light_ref(pos)
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        (self.is_coarse)(pos) || self.world.is_uniform_air(pos)
    }
}
