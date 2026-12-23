//! 占好几格的整机撞坏以后，剩下的看不见的占位格。
use mw_space_store::Space;
use mw_world::body::home_of;
use mw_world::{BlockPos, BlockRegistry, Body};

/// 主格已经不在的占位格，单机和服务端撞坏以后都把它们去掉。
#[must_use]
pub fn orphans(space: &Space, blocks: &dyn BlockRegistry) -> Vec<BlockPos> {
    let cells = space.cells().into_iter();
    cells
        .filter(|(at, block)| {
            matches!(blocks.body(*block), Some(Body::Fill(_)))
                && home_of(space, blocks, *at).is_none()
        })
        .map(|(at, _)| at)
        .collect()
}
