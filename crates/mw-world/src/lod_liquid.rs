//! 粗网格里的液体：水面与细网格同高，加载范围的边上不立侧面。
use crate::block::BlockId;
use crate::coords::BlockPos;
use crate::lod_near::Near;
use crate::world::BlockAccess;
use mw_coord::{coord, Coord};

/// 粗格里最高的同种液体格距格顶有几格：粗格顶面比真实液面高出的方块数。
pub(crate) fn drop(near: &Near, cell: [Coord; 3], id: BlockId, step: i32) -> u8 {
    let [x, y, z] = cell.map(|v| v * coord(step));
    let low = BlockPos::new(x, y, z);
    let wet = |dy: i32| {
        let mut row = (0..step * step).map(|k| low.offset([k % step, dy, k / step]));
        row.any(|p| near.at(p).id == id)
    };
    let top = (0..step).rev().find(|&dy| wet(dy));
    top.map_or(0, |dy| (step - 1 - dy) as u8)
}

/// 这个粗格还没载入。那边多半还是水，朝它画侧面就是立在海面上的一道黑线。
pub(crate) fn unloaded(world: &dyn BlockAccess, cell: [Coord; 3], step: i32) -> bool {
    let [x, y, z] = cell.map(|v| v * coord(step));
    world.real_block(BlockPos::new(x, y, z)).is_none()
}
