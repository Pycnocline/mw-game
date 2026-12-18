//! 网格任务用的世界快照：目标区块与其 26 个邻居的方块和光照副本。

use mw_world::{BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, Light, World, CHUNK_VOLUME};
use std::collections::HashMap;

type Entry = (Chunk, Option<Box<[u8; CHUNK_VOLUME]>>);

pub struct Snapshot {
    chunks: HashMap<ChunkPos, Entry>,
}

impl Snapshot {
    pub fn take(world: &World, center: ChunkPos) -> Self {
        let mut chunks = HashMap::new();
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let p = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                    if let Some(c) = world.chunk(p) {
                        let light = world.light_chunk(p).map(|l| Box::new(*l));
                        chunks.insert(p, (c.clone(), light));
                    }
                }
            }
        }
        Snapshot { chunks }
    }
}

impl BlockAccess for Snapshot {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.chunks
            .get(&pos.chunk())
            .map(|(c, _)| c.get(pos.local()))
    }

    /// 与 [`World`] 的约定一致：有光照数据时按位解包，没有时为 0。
    fn light(&self, pos: BlockPos) -> Light {
        match self.chunks.get(&pos.chunk()) {
            Some((_, Some(d))) => {
                let v = d[pos.local().index()];
                Light {
                    sky: v >> 4,
                    block: v & 15,
                }
            }
            _ => Light::default(),
        }
    }
}

/// 光照任务用的迷你世界：以 `center` 为中心的 5 × 5 × 5 区块的方块和光照副本。
/// 3 × 3 × 3 的范围要读方块，外围一圈只读已有光照。
pub fn light_world(world: &World, center: ChunkPos) -> World {
    let mut mini = World::new();
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let p = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                if let Some(c) = world.chunk(p) {
                    mini.insert_chunk(p, c.clone());
                    if let Some(l) = world.light_chunk(p) {
                        mini.set_light_chunk(p, Box::new(*l));
                    }
                    mini.set_light_revision(p, world.light_revision(p));
                }
            }
        }
    }
    mini
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, AIR};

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
    }
}
