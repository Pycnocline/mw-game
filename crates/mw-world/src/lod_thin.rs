//! 粗网格里的细柱、细墙和细梁：它们在粗格里永远是少数，按多数投票会消失，高塔就只剩几块
//! 浮在空中的楼板。投成空气的粗格，如果里面有一段贯穿整格、两侧都是空气的细长结构，仍按它画。
//!
//! 短的木桩、栅栏还是按多数投票，不放大；只认长过 [`LONG`] 格、两侧悬空的：地面、崖壁背后有实心方块，不会因此长高。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, CHUNK_SIZE};
use crate::lod_trunk::seen_at;
use crate::world::BlockAccess;

/// 至少连续这么长才算，格。
const LONG: usize = 12;

struct Look<'a> {
    world: &'a dyn BlockAccess,
    registry: &'a dyn BlockRegistry,
    /// 粗格边长；细的意思是不超过它的一半。
    step: i32,
    base: [i32; 3],
}

impl Look<'_> {
    fn at(&self, p: [i32; 3]) -> BlockId {
        let id = seen_at(self.world, self.registry, BlockPos::new(p[0], p[1], p[2]));
        if crate::cross_mesh::seen_far(self.registry, id) {
            id
        } else {
            AIR
        }
    }

    /// 能算结构的方块：树叶和液体不算。
    fn firm(&self, p: [i32; 3]) -> Option<BlockId> {
        let id = self.at(p);
        let plain = id != AIR
            && !self.registry.is_liquid(id)
            && !self.registry.def(id).is_some_and(|d| d.waving);
        plain.then_some(id)
    }

    /// 从 `p` 沿 `axis` 量，两侧都是空气而且厚度不超过半个粗格时，返回这一段从哪开始。
    fn slim(&self, p: [i32; 3], axis: usize) -> Option<i32> {
        let half = self.step / 2;
        let filled = |d: &i32| self.at(shift(p, axis, *d)) != AIR;
        let back = (1..=half).take_while(|d| filled(&-d)).count() as i32;
        let ahead = (1..=half).take_while(filled).count() as i32;
        (back + 1 + ahead <= half).then_some(p[axis] - back)
    }

    /// 从 `p` 起沿 `run` 贯穿整格，沿 `side` 看又细又长时，返回起点的方块。
    ///
    /// 中间穿过更粗的地方（楼板、箍）不算断，但那几格不计入长度，所以立在地上的短桩不会因为
    /// 脚下是地面就变长。骑在格线上的只认它开始的那一格，不会画成两倍粗。
    fn long(&self, p: [i32; 3], run: usize, side: usize) -> Option<BlockId> {
        let first = self.firm(p)?;
        let whole = (0..self.step).all(|d| {
            let q = shift(p, run, d);
            self.firm(q).is_some()
        });
        self.slim(p, side)?;
        let mut across = (0..3).filter(|&axis| axis != run);
        let mine = |axis: usize| {
            self.slim(p, axis)
                .is_none_or(|from| from >= self.base[axis])
        };
        if !whole || !across.all(mine) {
            return None;
        }
        let part = |d: i32| {
            let q = shift(p, run, d);
            self.firm(q).map(|_| self.slim(q, side).is_some())
        };
        let ahead = (0..CHUNK_SIZE).map_while(part);
        let back = (1..CHUNK_SIZE).map_while(|d| part(-d));
        let slender = ahead.chain(back).filter(|slim| *slim);
        (slender.take(LONG).count() == LONG).then_some(first)
    }
}

fn shift(mut p: [i32; 3], axis: usize, by: i32) -> [i32; 3] {
    p[axis] += by;
    p
}

/// 粗格 `cell` 里有贯穿整格的细长结构时返回它的方块。竖着的看左右或前后是否悬空，横着的看上下。
pub(crate) fn within(
    step: i32,
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    cell: [i32; 3],
) -> Option<BlockId> {
    let base = cell.map(|c| c * step);
    let look = Look {
        world,
        registry,
        step,
        base,
    };
    [
        (1, [0, 2], &[0, 2][..]),
        (0, [1, 2], &[1][..]),
        (2, [0, 1], &[1][..]),
    ]
    .into_iter()
    .find_map(|(run, [a, b], sides)| {
        (0..step * step).find_map(|k| {
            let p = shift(shift(base, a, k % step), b, k / step);
            sides.iter().find_map(|&side| look.long(p, run, side))
        })
    })
}
