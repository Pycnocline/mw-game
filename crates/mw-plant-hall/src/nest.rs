//! 嵌套层数：内层厂房的外壳立在外层内部。

use mw_enclosure::Interior;
use mw_world::BlockPos;

/// 最多嵌套层数，最外层为第 1 层。
pub const MAX_DEPTH: usize = 3;

/// `inner` 是否被 `outer` 从四个水平方向包住。
fn surrounds(outer: &Interior, inner: &Interior) -> bool {
    let (Some((a, b)), Some((min, max))) = (inner.bounds(), outer.bounds()) else {
        return false;
    };
    if a.x <= min.x || b.x >= max.x || a.z <= min.z || b.z >= max.z {
        return false;
    }
    let (x, z) = (a.x + (b.x - a.x) / 2, a.z + (b.z - a.z) / 2);
    let y = a.y;
    (b.x + 1..=max.x).any(|x| outer.contains(BlockPos::new(x, y, z)))
        && (min.x..a.x).any(|x| outer.contains(BlockPos::new(x, y, z)))
        && (b.z + 1..=max.z).any(|z| outer.contains(BlockPos::new(x, y, z)))
        && (min.z..a.z).any(|z| outer.contains(BlockPos::new(x, y, z)))
}

/// 各厂房的层数（从 1 起）。超过 [`MAX_DEPTH`] 的由 [`crate::evaluate`] 列为缺项。
pub fn depths(rooms: &[&Interior]) -> Vec<usize> {
    rooms
        .iter()
        .enumerate()
        .map(|(i, inner)| {
            let around = |(j, outer): &(usize, &&Interior)| *j != i && surrounds(outer, inner);
            1 + rooms.iter().enumerate().filter(around).count()
        })
        .collect()
}

/// 内层的开工洁净度下限：不低于自身声明，且严格高于每个外层声明（暂定规则）。
/// `outer` 为各外层厂房声明的下限。
pub fn inner_minimum(own: u8, outer: &[u8]) -> u8 {
    outer
        .iter()
        .fold(own, |need, &o| need.max(o.saturating_add(1)))
        .min(100)
}
