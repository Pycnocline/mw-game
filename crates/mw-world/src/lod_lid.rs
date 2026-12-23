//! 粗网格里盖在水上的冰：一层冰底下压着好几格水，按多数投票会变回水面。
//! 从上面看到的是冰，所以投成液体的粗格，如果大半的列最上面是冰，就按冰画。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::lod_near::{trait_bit as bit, Near};
use crate::mesh::FLAG_LIQUID_SURFACE;
use mw_coord::{coord, Coord};

/// 投出 `most` 的粗格该画成什么：盖着冰的水画成冰，其余不变。
pub(crate) fn shown(step: i32, near: &Near, cell: [Coord; 3], most: BlockId) -> BlockId {
    let lid = near.registry.is_liquid(most);
    let lid = lid.then(|| over_liquid(step, near, cell));
    lid.flatten().unwrap_or(most)
}

/// 粗格 `cell` 里盖住至少一半列的那种透明整方块，没有就是 `None`。
fn over_liquid(step: i32, near: &Near, cell: [Coord; 3]) -> Option<BlockId> {
    let base = cell.map(|c| c * coord(step));
    let at = |x, y, z| near.at(BlockPos::new(x, y, z));
    let mut found: Option<BlockId> = None;
    let mut columns = 0;
    for k in 0..step * step {
        let (x, z) = (base[0] + coord(k % step), base[2] + coord(k / step));
        let seen = |y: &Coord| at(x, *y, z).is(bit::VISIBLE);
        let Some(y) = (base[1]..base[1] + coord(step)).rev().find(seen) else {
            continue;
        };
        // 冰底下的水可能在下面那个粗格里。
        let top = at(x, y, z);
        let lid = top.is(bit::PANE) && at(x, y - 1, z).is(bit::LIQUID);
        if lid && found.is_none_or(|id| id == top.id) {
            found = Some(top.id);
            columns += 1;
        }
    }
    found.filter(|_| columns * 2 >= step * step)
}

/// 画成 `id` 的粗格是不是盖在水上的那种冰。
pub(crate) fn is_lid(step: i32, near: &Near, cell: [Coord; 3], id: BlockId) -> bool {
    over_liquid(step, near, cell) == Some(id)
}

/// 面外是 `outside` 时可以留下的标志：压在冰下的液面不当液面画。
pub(crate) fn calm(registry: &dyn BlockRegistry, outside: BlockId) -> u8 {
    match registry.is_translucent(outside) && !registry.is_liquid(outside) {
        true => !FLAG_LIQUID_SURFACE,
        false => !0,
    }
}
