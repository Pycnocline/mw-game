//! 在一个区块里找指定的方块，先看调色板，绝大多数纯地形区块不必逐格读。

use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, LocalPos, CHUNK_VOLUME};

/// `chunk` 里满足 `wanted` 的全部方块位置，按位置排序。区块未加载时为空。
pub(crate) fn find_blocks(
    world: &dyn BlockAccess,
    chunk: ChunkPos,
    wanted: impl Fn(BlockId) -> bool,
) -> Vec<BlockPos> {
    let origin = chunk.origin();
    let place = |i: usize| {
        let p = LocalPos::from_index(i);
        origin.offset([p.x, p.y, p.z].map(i32::from))
    };
    let mut found: Vec<BlockPos> = match world.chunk_ref(chunk) {
        Some(c) => {
            let hits: Vec<bool> = c.palette().iter().map(|&b| wanted(b)).collect();
            if !hits.contains(&true) {
                return Vec::new();
            }
            (0..CHUNK_VOLUME)
                .filter(|&i| hits[c.palette_index(i)])
                .map(place)
                .collect()
        }
        // 没有区块引用的世界视图只能逐格问。
        None => (0..CHUNK_VOLUME)
            .map(place)
            .filter(|&p| world.block(p).is_some_and(&wanted))
            .collect(),
    };
    found.sort();
    found
}
