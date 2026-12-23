//! 世界格子坐标的向量类型：随 [`mw_coord::Coord`] 的宽度取 `IVec3` 或 `I64Vec3`。

use glam::{DVec3, I64Vec3, IVec3};
use mw_coord::Coord;

/// 坐标宽度对应的三维整数向量。只为 [`CellVec`] 选类型，不用在别处实现。
pub trait CellScalar {
    /// 对应的向量类型。
    type Vector;
}

impl CellScalar for i32 {
    type Vector = IVec3;
}

impl CellScalar for i64 {
    type Vector = I64Vec3;
}

/// 世界里一格方块的坐标。默认是 `IVec3`，坐标换成 64 位后是 `I64Vec3`，两者用法相同。
pub type CellVec = <Coord as CellScalar>::Vector;

/// 连续位置所在的格子，各轴向下取整。
#[inline]
pub fn cell_at(p: DVec3) -> CellVec {
    let p = p.floor();
    CellVec::new(p.x as Coord, p.y as Coord, p.z as Coord)
}
