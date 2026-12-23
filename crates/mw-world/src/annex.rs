//! 附页：不属于地形、但要能按坐标读到的方块，例如载具上正在运转的设备。
//!
//! [`World::block`](crate::BlockAccess::block) 在没有载入的区块里会接着翻附页，所以各种读世界的
//! 规则不用改就认得它们。附页不算载入的区块：不参与存盘、网格、光照和遍历，
//! 写入不发事件，由调用方自己把变化告诉要知道的一方。附页的坐标要选在地形永远不会载入的地方；
//! 同一处地形载入后以地形为准。
use crate::block::BlockId;
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::world::World;
use std::sync::Arc;

impl World {
    /// 在附页上写一格，返回旧值。它和六个邻格所在的区块从此都读得到，没写过的是空气。
    pub fn set_annex(&mut self, pos: BlockPos, id: BlockId) -> BlockId {
        for face in Face::ALL {
            self.annex.entry(pos.neighbor(face).chunk()).or_default();
        }
        let chunk = self.annex.entry(pos.chunk()).or_default();
        if chunk.get(pos.local()) == id {
            return id;
        }
        Arc::make_mut(chunk).set(pos.local(), id)
    }

    /// 撕掉附页里 `gone` 选中的区块，之后读那里又是未载入。
    pub fn drop_annex(&mut self, gone: impl Fn(ChunkPos) -> bool) {
        self.annex.retain(|pos, _| !gone(*pos));
    }

    pub(crate) fn annexed(&self, pos: ChunkPos) -> Option<&Chunk> {
        // 绝大多数世界没有附页，不为它多算一次哈希。
        if self.annex.is_empty() {
            return None;
        }
        self.annex.get(&pos).map(|c| &**c)
    }
}

#[cfg(test)]
mod tests {
    use crate::{BlockAccess, BlockId, BlockPos, Chunk, World, AIR};

    #[test]
    fn annexed_blocks_are_read_but_never_count_as_terrain() {
        let mut w = World::new();
        let at = BlockPos::new(16, 1 << 30, -1);
        assert_eq!(w.block(at), None);
        assert_eq!(w.set_annex(at, BlockId(7)), AIR);
        assert_eq!(w.set_annex(at, BlockId(7)), BlockId(7));
        assert_eq!(w.block(at), Some(BlockId(7)));
        // 贴着边的邻格落在别的区块，也读得到。
        for step in [[-1, 0, 0], [0, 0, 1], [0, -1, 0]] {
            assert_eq!(w.block(at.offset(step)), Some(AIR));
        }
        assert!(w.chunk(at.chunk()).is_some());
        assert!(!w.is_loaded(at.chunk()));
        assert_eq!(w.loaded_count(), 0);
        assert_eq!(w.set_block(at, BlockId(8)), None);
        assert!(w.pending_events().is_empty());
        assert!(w.take_dirty().is_empty() && w.take_modified().is_empty());

        w.drop_annex(|c| c == at.chunk());
        assert_eq!(w.block(at), None);
        assert_eq!(w.block(at.offset([-1, 0, 0])), Some(AIR));
    }

    #[test]
    fn loaded_terrain_wins_over_the_annex() {
        let mut w = World::new();
        let at = BlockPos::new(1, 2, 3);
        w.set_annex(at, BlockId(7));
        w.insert_chunk(at.chunk(), Chunk::default());
        assert_eq!(w.block(at), Some(AIR));
    }
}
