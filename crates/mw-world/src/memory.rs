//! 区块数据的常驻内存：重新收拢久未写入的区块，以及方块与光照各占多少字节的读数。

use std::collections::HashSet;
use std::sync::Arc;

use crate::chunk::Chunk;
use crate::coords::ChunkPos;
use crate::world::World;

/// 一个世界里区块数据的常驻字节，见 [`World::memory`]。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldMemory {
    /// 已加载区块数。
    pub chunks: usize,
    /// 方块数据（调色板与逐格编号）的字节数，含与现状不同的光照基线。
    pub block_bytes: usize,
    /// 有光照数据的区块数。
    pub lit_chunks: usize,
    /// 光照数据的字节数，多个区块共用的同一份只计一次。
    pub light_bytes: usize,
}

impl World {
    /// 统计已加载区块的方块与光照字节。遍历全部区块，不要每帧调用。
    pub fn memory(&self) -> WorldMemory {
        // 基线通常就是同一份数据，编辑后光照还没算完的区块才另占一份。
        let separate = self.lit.iter().filter(|(pos, lit)| {
            let now = self.chunks.get(pos);
            !now.is_some_and(|c| Arc::ptr_eq(c, lit))
        });
        let baselines: usize = separate.map(|(_, c)| c.heap_bytes()).sum();
        let blocks: usize = self.chunks.values().map(|c| c.heap_bytes()).sum();
        let mut seen = HashSet::new();
        let own = self.light.values().filter(|l| seen.insert(Arc::as_ptr(l)));
        let light_bytes = own.map(|l| l.heap_bytes()).sum();
        WorldMemory {
            chunks: self.chunks.len(),
            block_bytes: blocks + baselines,
            lit_chunks: self.light.len(),
            light_bytes,
        }
    }

    /// 重新收拢一个区块。光照基线与它是同一份数据时一起换掉，不会变成两份。
    pub(crate) fn condense_chunk(&mut self, pos: ChunkPos) {
        let Some(chunk) = self.chunks.get_mut(&pos) else {
            return;
        };
        if chunk.uniform().is_some() || chunk.is_condensed() {
            return;
        }
        let mut small = Chunk::clone(chunk);
        if !small.condense() {
            return;
        }
        let small = Arc::new(small);
        if let Some(lit) = self.lit.get_mut(&pos) {
            if Arc::ptr_eq(lit, chunk) {
                *lit = Arc::clone(&small);
            }
        }
        *chunk = small;
    }
}
