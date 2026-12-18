use crate::{rated, Units};

pub fn cable_capacity(tier: u8) -> Units {
    [15, 60, 240, 900, 2_700, 9_000, 27_000, 81_000]
        .get(tier as usize)
        .copied()
        .unwrap_or(0)
}
pub fn parallel_capacity(tier: u8, count: u8) -> Option<Units> {
    (tier <= 7 && matches!(count, 1 | 2 | 4)).then(|| cable_capacity(tier) * u64::from(count))
}
pub fn cable_tier_ok(cable_rated: u8, segment_tier: u8) -> bool {
    cable_rated <= 7 && segment_tier <= cable_rated
}
pub fn transformer_capacity(high_tier: u8) -> Units {
    if (1..=7).contains(&high_tier) {
        rated(high_tier)
    } else {
        0
    }
}
pub fn port_cap(tier: u8, width: u8) -> Units {
    if tier <= 7 && matches!(width, 1 | 2 | 4) {
        rated(tier) * u64::from(width)
    } else {
        0
    }
}
