//! 流出区块里的结构方块：区块不在场时，已成形的结构按它最后的样子算。
//!
//! 只有成形结构用到的格子才记，区块一回来就作废，以真实世界为准。

use mw_world::{BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, Light, LightRows};
use std::collections::HashMap;

/// 不在场的区块里记得的方块。只按键查询，从不遍历，散列顺序不影响结果。
#[derive(Default)]
pub(crate) struct Memory(HashMap<ChunkPos, HashMap<BlockPos, BlockId>>);

impl Memory {
    /// 记下一格。
    pub(crate) fn keep(&mut self, pos: BlockPos, block: BlockId) {
        self.0.entry(pos.chunk()).or_default().insert(pos, block);
    }

    /// 区块流出之前同一批里还改过的格子：改成最后的样子。没有记着的区块不管。
    pub(crate) fn amend(&mut self, pos: BlockPos, block: BlockId) {
        if let Some(cells) = self.0.get_mut(&pos.chunk()) {
            cells.insert(pos, block);
        }
    }

    pub(crate) fn forget(&mut self, chunk: ChunkPos) {
        self.0.remove(&chunk);
    }

    pub(crate) fn holds(&self, chunk: ChunkPos) -> bool {
        self.0.contains_key(&chunk)
    }

    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.get(&pos.chunk())?.get(&pos).copied()
    }
}

/// 补上了记忆的世界：在场的区块读真实方块，不在场的只答得出成形结构用到的格子。
///
/// 读结构部件的下游要用它，不能直接读世界，否则会把没载入的格子当成被拆掉。
#[derive(Clone, Copy)]
pub struct Remembered<'a> {
    pub(crate) world: &'a dyn BlockAccess,
    pub(crate) memory: &'a Memory,
}

impl BlockAccess for Remembered<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.world.block(pos).or_else(|| self.memory.block(pos))
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.world.light(pos)
    }

    // 只记得零星几格的区块给不出整块引用，按没有引用处理。
    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.world.chunk_ref(pos)
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.world.light_ref(pos)
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.world.is_uniform_air(pos)
    }
}
