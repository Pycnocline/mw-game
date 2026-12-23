//! 设备站点收到区块加载事件时的两个快速判断：区块里有没有自己的方块、自己有没有记着里面的格子。
//! 绝大多数区块两样都没有，不必逐格读四千次。

use crate::coords::{BlockPos, ChunkPos, CHUNK_SIZE};
use crate::{BlockAccess, BlockId};
use mw_coord::{coord, Coord};
use std::ops::Range;

/// 这个区块里可不可能有满足 `wanted` 的方块。只看现有的方块种类，不逐格读；
/// 拿不到整块时（没载入，或视图只答得出几格）答是，由调用方照常逐格去读。
pub fn chunk_may_have<W: BlockAccess + ?Sized>(
    world: &W,
    chunk: ChunkPos,
    wanted: impl FnMut(BlockId) -> bool,
) -> bool {
    world
        .chunk_ref(chunk)
        .is_none_or(|c| c.present().any(wanted))
}

/// 与这个区块同一段 x 的坐标范围，用来从按坐标排序的表里取候选；取出后还要比对 [`BlockPos::chunk`]。
pub fn chunk_slab(chunk: ChunkPos) -> Range<BlockPos> {
    let x = chunk.origin().x;
    let edge = |x| BlockPos::new(x, Coord::MIN, Coord::MIN);
    edge(x)..edge(x.saturating_add(coord(CHUNK_SIZE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chunk, World};

    #[test]
    fn asks_about_blocks_that_are_still_there() {
        let (at, away) = (ChunkPos::new(-1, 0, 2), ChunkPos::new(5, 0, 0));
        let (stone, lamp) = (BlockId(1), BlockId(7));
        let mut world = World::new();
        world.insert_chunk(at, Chunk::filled(stone));
        let has = |w: &World| chunk_may_have(w, at, |b| b == lamp);
        assert!(!has(&world));
        let cell = at.origin().offset([3, 4, 5]);
        world.set_block(cell, lamp);
        assert!(has(&world));
        world.set_block(cell, stone);
        assert!(!has(&world), "拆掉后调色板里的旧项不算");
        assert!(chunk_may_have(&world, away, |_| false), "没载入的说不准");
    }

    #[test]
    fn the_slab_covers_every_cell_of_the_chunk() {
        let at = ChunkPos::new(-1, 3, 2);
        let slab = chunk_slab(at);
        let last = at.origin().offset([15, 15, 15]);
        assert!(slab.contains(&at.origin()) && slab.contains(&last));
        assert!(!slab.contains(&at.origin().offset([-1, 0, 0])));
        assert!(!slab.contains(&at.origin().offset([16, 0, 0])));
    }
}
