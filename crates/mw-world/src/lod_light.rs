//! 粗网格的取光：一个粗面只取一份光照。
//!
//! 平时取面外正中那一格。那一格可能是没画出来的细柱、矮桩，里面没有光，
//! 照着取会在远处地面上留下一块黑斑，这时改到同一个粗格里找空处。

use crate::coords::{BlockPos, Face};
use crate::lod_near::{trait_bit as bit, Near};
use crate::world::Light;
use mw_coord::{coord, Coord};

/// 粗格 `cell` 朝 `face` 的面受到的光，`s` 是粗格边长。
pub(crate) fn outside(near: &Near, cell: [Coord; 3], face: Face, s: i32) -> Light {
    let (n, u, v) = face.axes();
    let [x, y, z] = cell.map(|c| c * coord(s));
    let low = BlockPos::new(x, y, z);
    // 从面往外第 `out` 层、层内第 (`i`, `j`) 格。
    let at = |out: i32, i: i32, j: i32| {
        low.offset(std::array::from_fn(|a| match n[a] {
            1 => s + out,
            -1 => -1 - out,
            _ => u[a].abs() * i + v[a].abs() * j,
        }))
    };
    let world = near.world;
    let blocked = |p: BlockPos| near.at(p).is(bit::OPAQUE);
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
