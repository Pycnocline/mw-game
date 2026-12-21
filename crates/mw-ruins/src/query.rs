//! 遗迹位置的纯查询：不读区块、不要求区块已加载，结果只由种子与矩形决定。

use crate::{anchor_in_cell, ruin_reach, Anchor, RuinConfig, SeededRolls};
use mw_worldgen::terrain::HeightSource;

/// 一次查询最多枚举的单元数。罗盘范围 256 格只有 6×6 个单元；超过上限的矩形返回空，不做无界循环。
pub const MAX_QUERY_CELLS: i64 = 1 << 16;

/// 足迹（锚点 ±[`ruin_reach`]）与闭矩形 `[min, max]`（`[x, z]`）相交的遗迹锚点，
/// 按单元 z 升序、再 x 升序排列。与区块阶段使用同一个 `anchor_in_cell`，所以和实际生成的遗迹逐个对应。
/// 矩形反向（`min` 大于 `max`）或单元数超过 [`MAX_QUERY_CELLS`] 时返回空。
pub fn ruin_anchors_in(
    cfg: &RuinConfig,
    seed: i64,
    height: &dyn HeightSource,
    min: [i64; 2],
    max: [i64; 2],
) -> Vec<Anchor> {
    let d = ruin_reach();
    if cfg.cell <= 0 || min[0] > max[0] || min[1] > max[1] {
        return vec![];
    }
    let span = |lo: i64, hi: i64| {
        Some((
            lo.checked_sub(d)?.div_euclid(cfg.cell),
            hi.checked_add(d)?.div_euclid(cfg.cell),
        ))
    };
    let (Some((x0, x1)), Some((z0, z1))) = (span(min[0], max[0]), span(min[1], max[1])) else {
        return vec![];
    };
    if (x1 - x0 + 1).saturating_mul(z1 - z0 + 1) > MAX_QUERY_CELLS {
        return vec![];
    }
    let rolls = SeededRolls { seed };
    let near = |v: i64, lo: i64, hi: i64| v >= lo.saturating_sub(d) && v <= hi.saturating_add(d);
    let mut out = vec![];
    for cz in z0..=z1 {
        for cx in x0..=x1 {
            if let Some(a) = anchor_in_cell(cfg, &rolls, height, seed, cx, cz) {
                if near(a.x, min[0], max[0]) && near(a.z, min[1], max[1]) {
                    out.push(a);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl HeightSource for Flat {
        fn surface(&self, _: i64, _: i64, _: i64) -> i64 {
            70
        }
    }

    #[test]
    fn empty_or_unbounded_rectangles_return_nothing() {
        let cfg = RuinConfig::default();
        assert!(ruin_anchors_in(&cfg, 1, &Flat, [5, 0], [4, 0]).is_empty());
        assert!(ruin_anchors_in(&cfg, 1, &Flat, [i64::MIN, 0], [i64::MAX, 0]).is_empty());
        assert!(ruin_anchors_in(&cfg, 1, &Flat, [-1 << 40, 0], [1 << 40, 8]).is_empty());
    }

    #[test]
    fn splitting_a_rectangle_finds_the_same_anchors() {
        let cfg = RuinConfig::default();
        let all = ruin_anchors_in(&cfg, 7, &Flat, [-700, -700], [700, 700]);
        assert!(all.len() > 20);
        let mut parts = ruin_anchors_in(&cfg, 7, &Flat, [-700, -700], [-1, 700]);
        parts.extend(ruin_anchors_in(&cfg, 7, &Flat, [0, -700], [700, 700]));
        let key = |a: &Anchor| (a.z.div_euclid(128), a.x.div_euclid(128));
        parts.sort_by_key(key);
        parts.dedup();
        let mut want = all.clone();
        want.sort_by_key(key);
        assert_eq!(parts, want);
    }
}
