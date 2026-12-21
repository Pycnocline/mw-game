//! 随气候连续变化的地形起伏。把各生态的 [`Relief`] 放在气候表的格心上做双线性插值，
//! 主、变体两张表再按变体噪声渐变混合，所以跨生态时地形没有接缝。

use crate::biome::Relief;
use crate::climate::{LatticeClimate, BIOME_TABLE};

/// 相邻两档格心之间的气候值距离。
const TIER_SPAN: i64 = 400;
/// 变体噪声在 ±这个值以内时两张表渐变混合。
const BLEND: i64 = 180;

fn axis(v: i64) -> (usize, usize, i64) {
    let p = (v + 2 * TIER_SPAN).clamp(0, 4 * TIER_SPAN);
    let i = (p / TIER_SPAN).min(3);
    (i as usize, i as usize + 1, p - i * TIER_SPAN)
}

/// 该列的起伏。
pub fn relief_at(c: &LatticeClimate, seed: i64, x: i64, z: i64) -> Relief {
    let (t0, t1, ft) = axis(c.temperature.sample(seed, x, z));
    let (h0, h1, fh) = axis(c.humidity.sample(seed, x, z));
    let w = ((c.variety.sample(seed, x, z) + BLEND) * 1024 / (2 * BLEND)).clamp(0, 1024);
    let cell = |t: usize, h: usize| {
        let (a, b) = BIOME_TABLE[t][h];
        let (a, b) = (a.relief(), b.relief());
        let mix = |a: i64, b: i64| a + (b - a) * w / 1024;
        (mix(a.hills, b.hills), mix(a.peaks, b.peaks))
    };
    let lerp = |a: i64, b: i64, f: i64| a + (b - a) * f / TIER_SPAN;
    let (a, b, c2, d) = (cell(t0, h0), cell(t0, h1), cell(t1, h0), cell(t1, h1));
    Relief {
        hills: lerp(lerp(a.0, b.0, fh), lerp(c2.0, d.0, fh), ft),
        peaks: lerp(lerp(a.1, b.1, fh), lerp(c2.1, d.1, fh), ft),
    }
}
