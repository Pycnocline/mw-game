//! 粗网格里的树干：一根一格粗的树干在粗格里永远是少数，按多数投票会消失，
//! 树冠就浮在空中。投成空气的粗格，如果里面有一整段树干、往上能接到树冠，仍按树干画。

use crate::block::{BlockId, AIR};
use crate::coords::BlockPos;
use crate::lod_near::{trait_bit as bit, Far, Near};
use mw_coord::{coord, Coord};

/// 往上最多找几格方块的树冠。
const REACH: i32 = 24;

/// 方块列里的一格是什么。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Trunk(BlockId),
    Crown,
}

fn part(at: Far) -> Option<Part> {
    if at.seen == AIR {
        return None;
    }
    if at.is(bit::FAR_OPAQUE) {
        return Some(Part::Trunk(at.seen));
    }
    // 树叶是镂空方块：挡不住光、不是液体和玻璃，也不是十字花草。
    let leafy = at.is(bit::FAR) && !at.is(bit::FAR_LIQUID | bit::FAR_CLEAR);
    leafy.then_some(Part::Crown)
}

/// 粗格 `cell` 里有一根通到树冠的树干时返回树干方块。
///
/// 树干指从粗格底部起不断开、往上碰到树叶的一列，紧挨树叶的同种实心方块至少两格高。
/// 石柱、栅栏这类上面没有树叶的不算。
pub(crate) fn under_crown(step: i32, near: &Near, cell: [Coord; 3]) -> Option<BlockId> {
    let base = cell.map(|c| c * coord(step));
    (0..step * step).find_map(|k| {
        let (x, z) = (base[0] + coord(k % step), base[2] + coord(k / step));
        // 列里紧挨树冠的那种实心方块和它连续的格数；下面可以是泥土等别的实心方块。
        let mut trunk: Option<(BlockId, u32)> = None;
        for y in base[1]..base[1] + coord(step + REACH) {
            match part(near.at(BlockPos::new(x, y, z))) {
                Some(Part::Trunk(id)) => {
                    let run = trunk.filter(|t| t.0 == id).map_or(0, |t| t.1);
                    trunk = Some((id, run + 1));
                }
                Some(Part::Crown) => return trunk.filter(|t| t.1 >= 2).map(|t| t.0),
                None => return None,
            }
        }
        None
    })
}
