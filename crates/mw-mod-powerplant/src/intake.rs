//! 世界里的一格变成什么，记进各张表；区块加载时先判断要不要逐格看。

use crate::site::PowerPlantSite;
use mw_world::{chunk_may_have, chunk_slab, BlockAccess, BlockId, BlockPos, ChunkPos};

impl PowerPlantSite {
    /// 刚加载的区块里有没有自己的方块，或有没有记着的格子要核对。
    pub(crate) fn concerns(&self, world: &dyn BlockAccess, chunk: ChunkPos) -> bool {
        let ours = |b: BlockId| {
            self.screens.is_screen(b)
                || self.plume == Some(b)
                || self.controllers.contains_key(&b)
                || self.glows.contains_key(&b)
        };
        let mut dressed = self.dressed.range(chunk_slab(chunk));
        chunk_may_have(world, chunk, ours)
            || dressed.any(|p| p.chunk() == chunk)
            || self.screens.any_in(chunk)
            || self.mouths.any_in(chunk)
    }

    pub(crate) fn observe(&mut self, pos: BlockPos, block: BlockId) {
        self.screens.observe(pos, block);
        self.mouths.observe(pos, self.plume == Some(block));
        if self.controllers.contains_key(&block) {
            self.tracked.insert(pos);
        }
        match self.glows.get(&block) {
            Some(g) if block != g.base => self.dressed.insert(pos),
            _ => self.dressed.remove(&pos),
        };
    }
}
