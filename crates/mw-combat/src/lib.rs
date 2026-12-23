//! Integer combat rules. The host supplies target classifications, positions,
//! clocks and deterministic rolls and applies damage to its own entities.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod anger;
mod damage;
mod drops;
mod elite;
mod hound;
mod knockback;
mod mobs;
mod save;
mod shield;
pub mod tools_base_turrets_later;
pub mod tools_hostile_fauna_later;
pub mod tools_mob_variants_later;
pub mod tools_neutral_anger_later;
mod turret;

pub use anger::*;
pub use damage::*;
pub use drops::*;
pub use elite::*;
pub use hound::*;
pub use knockback::*;
pub use mobs::*;
use mw_coord::Coord;
pub use shield::*;
pub use turret::*;

pub const JUDGE_RANGE: u32 = 10_000;
pub fn judge(seed: u64, keys: &[u64]) -> u32 {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut h = seed;
    for &key in keys {
        let mut z = (h ^ key.wrapping_mul(STEP)).wrapping_add(STEP);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h = z ^ (z >> 31);
    }
    (h % u64::from(JUDGE_RANGE)) as u32
}

// Check each axis before squaring, even when positions straddle the coordinate limits.
fn within(a: [Coord; 3], b: [Coord; 3], radius: u32) -> Option<u64> {
    let mut square = 0;
    for (x, y) in a.into_iter().zip(b) {
        let d = u64::from(x.abs_diff(y));
        if d > u64::from(radius) {
            return None;
        }
        square += d * d;
    }
    (square <= u64::from(radius).pow(2)).then_some(square)
}
