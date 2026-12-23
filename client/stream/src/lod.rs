//! 远处区块用粗网格：按水平区块距离分环，每环一个合并步长。
//! 已经用粗网格的区块要走近一圈才换回，避免玩家在环边界来回走时反复重建。

use mw_coord::gap_sq;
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
    gap_sq(p.x, center.x) + gap_sq(p.z, center.z)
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

/// 装饰草的三圈范围（水平区块数）：`[i]` 以内画到第 `i + 1` 档，全 0 为不画。
/// 必须由外到内递减，见 [`cover_rings`]。
pub type CoverRings = [i32; 3];

/// 装饰草最远一圈为 `reach` 个区块时的三圈范围，往外逐圈变稀。0 为不画。
pub fn cover_rings(reach: i32) -> CoverRings {
    let reach = reach.max(0);
    [reach, (reach * 2 + 1) / 3, (reach * 4 + 5) / 9]
}

/// 第 `rank` 档（1 到 3）的草保证还在的水平距离（方块，从玩家算起）。渲染器要让草随距离缩短的话，
/// 应当在这个距离之前缩到零：再远就可能已经不在网格里。
pub fn cover_reach(rings: &CoverRings, rank: usize) -> i32 {
    let ring = rings[rank.clamp(1, 3) - 1];
    (ring - 1).max(0) * mw_world::CHUNK_SIZE
}

/// `p` 处装饰草画到第几档。`current` 是现有网格的档位，已经画着的多留一圈才减。
pub fn cover_at(rings: &CoverRings, center: ChunkPos, p: ChunkPos, current: u8) -> u8 {
    let d2 = flat_dist_sq(center, p);
    let level = |margin: i32| {
        let inside = |r: &&i32| **r > 0 && d2 < i64::from(**r + margin).pow(2);
        rings.iter().take_while(inside).count() as u8
    };
    level(0).max(level(HYSTERESIS).min(current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::coord;

    const RINGS: [LodRing; 2] = [LodRing { from: 6, step: 2 }, LodRing { from: 10, step: 4 }];
    const C: ChunkPos = ChunkPos::new(0, 0, 0);

    fn at(x: i32) -> ChunkPos {
        ChunkPos::new(coord(x), 0, 0)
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
    fn cover_thins_out_ring_by_ring_and_holds_at_the_edges() {
        let rings = cover_rings(9);
        assert_eq!(rings, [9, 6, 4]);
        assert_eq!(cover_rings(0), [0; 3]);
        let fresh = |x| cover_at(&rings, C, at(x), 0);
        assert_eq!([3, 4, 5, 6, 8, 9].map(fresh), [3, 2, 2, 1, 1, 0]);
        // 已画着的走出一圈才减，走回来不会来回换。
        assert_eq!(cover_at(&rings, C, at(4), 3), 3);
        assert_eq!(cover_at(&rings, C, at(5), 3), 2);
        assert_eq!(cover_at(&rings, C, at(9), 1), 1);
        assert_eq!(cover_at(&[0; 3], C, C, 3), 0);
        // 保证距离以内的草，不论玩家站在区块的哪一边，都还在网格里。
        assert_eq!([1, 2, 3].map(|r| cover_reach(&rings, r)), [128, 80, 48]);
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
