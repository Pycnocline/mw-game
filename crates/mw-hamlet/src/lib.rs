//! 自然生成的小村：三间小屋围着一口井，立在一小块整平的草地上。
//!
//! 布局只依赖种子和高度来源。村子整个落在自己的单元里，区块生成不必看邻单元。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod layout;
mod stage;

pub use layout::{block_at, landmarks, residents, Cell};
pub use stage::{dress, HamletStage, BLOCKS};

use mw_worldgen::hash::{below, hash3};
use mw_worldgen::terrain::HeightSource;

/// 单元边长（格）。
pub const CELL: i64 = 320;
/// 村子中心离单元边的最小距离。
const MARGIN: i64 = 48;
/// 整平地块的半径。
pub const RADIUS: i64 = 10;
/// 一个单元里有村子的万分率（还要地势够平）。
const PRESENT: u64 = 7000;
/// 中心太低（水边）不建村。
const MIN_SURFACE: i64 = 64;
/// 地块内允许的高差。
const MAX_SLOPE: i64 = 4;
const SALT: u32 = 0x484D_0000;

/// 一座村子的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    /// 所在单元。
    pub cell: [i64; 2],
    /// 中心（井）的 x。
    pub x: i64,
    /// 整平后的地面高度。
    pub y: i64,
    /// 中心的 z。
    pub z: i64,
}

/// 单元 `(cx, cz)` 里的村子；地势不合适或没掷中时为空。
pub fn site_in_cell(seed: i64, height: &dyn HeightSource, cx: i64, cz: i64) -> Option<Site> {
    let roll = |slot, n| below(hash3(seed, SALT + slot, cx, 0, cz), n);
    if roll(0, 10_000) >= PRESENT {
        return None;
    }
    let span = (CELL - 2 * MARGIN) as u64;
    let at = |c: i64, slot| Some(c.checked_mul(CELL)? + MARGIN + roll(slot, span) as i64);
    let (x, z) = (at(cx, 1)?, at(cz, 2)?);
    let y = height.surface(seed, x, z);
    if y < MIN_SURFACE {
        return None;
    }
    let (mut min, mut max) = (y, y);
    for dx in [-RADIUS, -RADIUS / 2, 0, RADIUS / 2, RADIUS] {
        for dz in [-RADIUS, -RADIUS / 2, 0, RADIUS / 2, RADIUS] {
            let h = height.surface(seed, x + dx, z + dz);
            min = min.min(h);
            max = max.max(h);
        }
    }
    (max - min <= MAX_SLOPE).then_some(Site {
        cell: [cx, cz],
        x,
        y,
        z,
    })
}

/// 地块和 `[min, max]`（x、z）范围相交的村子。
pub fn sites_in(seed: i64, height: &dyn HeightSource, min: [i64; 2], max: [i64; 2]) -> Vec<Site> {
    let cells = |i: usize| (min[i] - RADIUS).div_euclid(CELL)..=(max[i] + RADIUS).div_euclid(CELL);
    let mut out = Vec::new();
    for cx in cells(0) {
        for cz in cells(1) {
            let Some(s) = site_in_cell(seed, height, cx, cz) else {
                continue;
            };
            if s.x + RADIUS >= min[0]
                && s.x - RADIUS <= max[0]
                && s.z + RADIUS >= min[1]
                && s.z - RADIUS <= max[1]
            {
                out.push(s);
            }
        }
    }
    out
}
