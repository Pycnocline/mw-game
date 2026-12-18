//! The sun: a day curve and a sky check, both integer and driven by game time.
//!
//! A day is 20 minutes: 2 of sunrise, 8 of day, 2 of sunset, 8 of night. The
//! factory resets each solar source's output at every whole second of game time,
//! so any slicing of time gives the same result.

use mw_world::{BlockAccess, BlockId, BlockPos};

pub const DAY_MS: u64 = 1_200_000;
const RISE_MS: u64 = 120_000;
const NOON_END_MS: u64 = 600_000;
const SET_END_MS: u64 = 720_000;

/// How a free source gets its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeModel {
    /// Peak output in daylight, nothing at night or without an open sky.
    Sun,
}

/// Sunlight at game time `ms`, in thousandths of the peak. The day starts at the
/// beginning of sunrise.
pub fn sun_permille(ms: u64) -> u64 {
    let t = ms % DAY_MS;
    if t < RISE_MS {
        t * 1000 / RISE_MS
    } else if t < NOON_END_MS {
        1000
    } else if t < SET_END_MS {
        (SET_END_MS - t) * 1000 / (SET_END_MS - NOON_END_MS)
    } else {
        0
    }
}

/// Nothing but air above `pos`, up to the first unloaded cell or `limit` blocks.
pub fn sky_open(world: &dyn BlockAccess, pos: BlockPos, limit: i32) -> bool {
    (1..=limit).all(|dy| {
        world
            .block(BlockPos::new(pos.x, pos.y + dy, pos.z))
            .is_none_or(|b| b == BlockId(0))
    })
}
