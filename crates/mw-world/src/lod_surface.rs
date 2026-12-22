//! 粗格顶面用哪种方块的贴图。粗格按整格多数取代表方块，草地下面几层泥土多过表面一层草，
//! 顶面照代表方块画就成了一块块褐色。从上面看到的是每一列最高的那个方块，顶面按它们画。
use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, Face};
use crate::lod_trunk::seen_at;
use crate::world::BlockAccess;

/// 代表方块为 `id` 的粗格在 `face` 这一面该按哪种方块取贴图。只改实心地面的顶面：
/// 水面、树冠和其他面照旧；格里一半以上的列没有实心顶时（树干、细柱）也照旧。
pub(crate) fn shown(
    step: i32,
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    cell: [i32; 3],
    face: Face,
    id: BlockId,
) -> BlockId {
    let ground = |id| registry.is_opaque(id) && !registry.def(id).is_some_and(|d| d.waving);
    if face != Face::PosY || !ground(id) {
        return id;
    }
    // 各列最高的可见方块，连同它所在的层。
    let tops: Vec<(BlockId, i32)> = (0..step * step)
        .filter_map(|column| {
            let (dx, dz) = (column % step, column / step);
            (0..step).rev().find_map(|dy| {
                let p = BlockPos::new(
                    cell[0] * step + dx,
                    cell[1] * step + dy,
                    cell[2] * step + dz,
                );
                let top = seen_at(world, registry, p);
                crate::cross_mesh::seen_far(registry, top).then_some((top, dy))
            })
        })
        .filter(|&(top, _)| ground(top))
        .collect();
    if tops.len() * 2 < (step * step) as usize {
        return id;
    }
    // 列数最多的；同数取高的，再同取编号小的。
    let rank = |block: BlockId| {
        let same = tops.iter().filter(|t| t.0 == block);
        let high = same.clone().map(|t| t.1).max();
        (same.count(), high, std::cmp::Reverse(block.0))
    };
    tops.iter()
        .map(|t| t.0)
        .max_by_key(|&block| rank(block))
        .unwrap_or(id)
}
