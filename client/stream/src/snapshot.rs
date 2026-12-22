//! 网格任务用的世界快照：目标区块与其 26 个邻居的方块和光照副本。

use mw_world::{
    BlockAccess, BlockId, BlockPos, Chunk, ChunkCuts, ChunkPos, Light, LightRows, SharedChunk,
};
use std::collections::HashMap;
use std::sync::Arc;

type Entry = (Arc<Chunk>, Option<Arc<LightRows>>, Option<ChunkCuts>);

/// 网格任务用的世界快照：目标区块与其 26 个邻居。数据与世界共享（写时复制），
/// 主线程只收集指针，由工作线程用 [`Snapshot::from_shared`] 拼出来。
pub struct Snapshot {
    chunks: HashMap<ChunkPos, Entry>,
}

impl Snapshot {
    /// 直接从世界取（测试用）。
    #[cfg(test)]
    pub fn take(world: &mw_world::World, center: ChunkPos) -> Self {
        Self::from_shared(world.share_around(center, 1))
    }

    pub fn from_shared(parts: Vec<SharedChunk>) -> Self {
        Snapshot {
            chunks: parts
                .into_iter()
                .map(|p| (p.pos, (p.chunk, p.light, p.cuts)))
                .collect(),
        }
    }
}

impl BlockAccess for Snapshot {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.chunks
            .get(&pos.chunk())
            .map(|(c, ..)| c.get(pos.local()))
    }

    fn cut_faces(&self, pos: BlockPos) -> u8 {
        self.chunks
            .get(&pos.chunk())
            .and_then(|(.., cuts)| cuts.as_ref())
            .and_then(|c| c.get(&(pos.local().index() as u16)).copied())
            .unwrap_or(0)
    }

    /// 与 [`World`] 的约定一致：有光照数据时按位解包，没有时为 0。
    fn light(&self, pos: BlockPos) -> Light {
        match self.chunks.get(&pos.chunk()) {
            Some((_, Some(d), _)) => {
                let v = d[pos.local().index()];
                Light {
                    sky: v >> 4,
                    block: v & 15,
                }
            }
            _ => Light::default(),
        }
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos).map(|(c, ..)| &**c)
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.chunks.get(&pos).and_then(|(_, l, _)| l.as_deref())
    }

    /// 没有载入的区块读出来处处是空，按空气算，网格器就不会逐格来问。
    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.chunks.get(&pos).is_none_or(|(c, ..)| c.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, World, AIR};

    #[test]
    fn matches_world_for_blocks_and_missing_chunks() {
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(BlockId(3)));
        let s = Snapshot::take(&w, ChunkPos::new(0, 0, 0));
        assert_eq!(s.block(BlockPos::new(5, 5, 5)), Some(BlockId(3)));
        assert_eq!(s.block(BlockPos::new(-1, 0, 0)), None);
        // 快照与世界之后的修改互不影响。
        w.set_block(BlockPos::new(5, 5, 5), AIR);
        assert_eq!(s.block(BlockPos::new(5, 5, 5)), Some(BlockId(3)));
        assert!(s.chunk_ref(ChunkPos::new(0, 0, 0)).is_some());
        assert!(s.chunk_ref(ChunkPos::new(-1, 0, 0)).is_none());
        assert!(!s.is_uniform_air(ChunkPos::new(0, 0, 0)));
        assert!(s.is_uniform_air(ChunkPos::new(-1, 0, 0)));
        assert!(s.light_ref(ChunkPos::new(0, 0, 0)).is_none());
        let mut w_air = World::new();
        w_air.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        let s_air = Snapshot::take(&w_air, ChunkPos::new(0, 0, 0));
        assert!(s_air.is_uniform_air(ChunkPos::new(0, 0, 0)));
    }
}
