//! 粗网格的取光：一个粗面只取一份光照。
//!
//! 平时取面外正中那一格。那一格可能是没画出来的细柱、矮桩，里面没有光，
//! 照着取会在远处地面上留下一块黑斑，这时改到同一个粗格里找空处。

use crate::block::BlockRegistry;
use crate::coords::{BlockPos, Face};
use crate::world::{BlockAccess, Light};

/// 粗格 `cell` 朝 `face` 的面受到的光，`s` 是粗格边长。
pub(crate) fn outside(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    cell: [i32; 3],
    face: Face,
    s: i32,
) -> Light {
    let (n, u, v) = face.axes();
    // 从面往外第 `out` 层、层内第 (`i`, `j`) 格。
    let at = |out: i32, i: i32, j: i32| {
        let p: [i32; 3] = std::array::from_fn(|a| {
            let base = cell[a] * s;
            match n[a] {
                1 => base + s + out,
                -1 => base - 1 - out,
                _ => base + u[a].abs() * i + v[a].abs() * j,
            }
        });
        BlockPos::new(p[0], p[1], p[2])
    };
    let blocked = |p: BlockPos| world.block(p).is_some_and(|id| registry.is_opaque(id));
    let middle = at(0, s / 2, s / 2);
    if !blocked(middle) {
        return world.light(middle);
    }
    // 贴着面的一层最准；整层都被占住才往外找。
    (0..s)
        .find_map(|out| {
            (0..s * s)
                .map(|k| at(out, k % s, k / s))
                .filter(|&p| !blocked(p))
                .map(|p| world.light(p))
                .max_by_key(|l| (l.sky, l.block))
        })
        .unwrap_or_else(|| world.light(middle))
}
