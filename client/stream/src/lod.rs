//! 远处区块用粗网格：按水平区块距离分环，每环一个合并步长。
//! 已经用粗网格的区块要走近一圈才换回，避免玩家在环边界来回走时反复重建。

use mw_world::ChunkPos;

/// 水平距离达到 `from` 个区块时，用 `step`（2、4、8）合并方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LodRing {
    pub from: i32,
    pub step: i32,
}

/// 加载半径 `radius_h` 和细节距离 `detail`（区块，细节距离内用完整网格）对应的粗网格环：
/// 从 `detail` 起合并 2 格；细节距离之外还有 6 个区块以上时，再在中间起合并 4 格。
/// 细节距离够大（几乎覆盖整个加载范围）就没有粗网格。半径 14、细节距离 7 得到 7 和 10。
pub fn rings_for(radius_h: i32, detail: i32) -> Vec<LodRing> {
    let detail = detail.max(2);
    if detail >= radius_h - 1 {
        return Vec::new();
    }
    let mut rings = vec![LodRing {
        from: detail,
        step: 2,
    }];
    if radius_h - detail >= 6 {
        rings.push(LodRing {
            from: detail + (radius_h - detail) / 2,
            step: 4,
        });
    }
    rings
}

/// 换回更细一环前要多走近的区块数。
pub const HYSTERESIS: i32 = 1;

fn flat_dist_sq(center: ChunkPos, p: ChunkPos) -> i64 {
    let (dx, dz) = (i64::from(p.x - center.x), i64::from(p.z - center.z));
    dx * dx + dz * dz
}

/// `p` 该用的合并步长，1 表示细网格。`current` 是它现有网格的步长。
pub fn step_for(rings: &[LodRing], center: ChunkPos, p: ChunkPos, current: i32) -> i32 {
    let d2 = flat_dist_sq(center, p);
    let reaches = |r: &LodRing, margin: i32| {
        let from = i64::from((r.from - margin).max(0));
        d2 >= from * from
    };
    let fresh = rings
        .iter()
        .filter(|r| reaches(r, 0))
        .map(|r| r.step)
        .max()
        .unwrap_or(1);
    // 已是粗网格时，只有走进“环边界减滞后量”以内才换细。
    let held = rings
        .iter()
        .filter(|r| reaches(r, HYSTERESIS))
        .map(|r| r.step)
        .max()
        .unwrap_or(1);
    if current > fresh {
        held.max(fresh).min(current)
    } else {
        fresh
    }
}

/// `p` 是否画蓬松树叶。`radius` 为 0 时都不画；已经画着的多留一圈才撤掉。
pub fn bushy_at(radius: i32, center: ChunkPos, p: ChunkPos, current: bool) -> bool {
    let reach = i64::from(radius + if current { HYSTERESIS } else { 0 });
    radius > 0 && flat_dist_sq(center, p) < reach * reach
}

#[cfg(test)]
mod tests {
    use super::*;

    const RINGS: [LodRing; 2] = [LodRing { from: 6, step: 2 }, LodRing { from: 10, step: 4 }];
    const C: ChunkPos = ChunkPos::new(0, 0, 0);

    fn at(x: i32) -> ChunkPos {
        ChunkPos::new(x, 0, 0)
    }

    #[test]
    fn no_rings_means_fine_everywhere() {
        assert_eq!(step_for(&[], C, at(50), 1), 1);
    }

    #[test]
    fn bushy_leaves_stay_near_and_do_not_flicker_at_the_edge() {
        assert!(!bushy_at(0, C, C, true));
        assert!(bushy_at(3, C, at(2), false) && !bushy_at(3, C, at(3), false));
        assert!(bushy_at(3, C, at(3), true) && !bushy_at(3, C, at(4), true));
    }

    #[test]
    fn distance_picks_the_ring() {
        let s = |x| step_for(&RINGS, C, at(x), 1);
        assert_eq!((s(5), s(6), s(9), s(10), s(30)), (1, 2, 2, 4, 4));
    }

    #[test]
    fn a_coarse_chunk_stays_coarse_until_clearly_inside() {
        // Chunk 5 would be fine from scratch, but one that is already coarse
        // keeps its step until it is a full chunk inside the ring edge.
        assert_eq!(step_for(&RINGS, C, at(5), 2), 2);
        assert_eq!(step_for(&RINGS, C, at(4), 2), 1);
        assert_eq!(step_for(&RINGS, C, at(9), 4), 4);
        assert_eq!(step_for(&RINGS, C, at(8), 4), 2);
    }
}
