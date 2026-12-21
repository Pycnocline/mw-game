//! The wind: gusts that depend only on game time.
//!
//! Game time is cut into five-minute windows. Each window is calm, normal or a
//! gale, picked by a fixed hash of the window number, so any slicing of time and
//! any process give the same wind. Strengths are provisional (待平衡).

/// Length of one weather window, in game milliseconds.
pub const WINDOW_MS: u64 = 300_000;
/// Strength of a calm window, in thousandths of the maximum output.
pub const CALM_PERMILLE: u64 = 430;
/// Strength of a normal window.
pub const NORMAL_PERMILLE: u64 = 710;
/// Strength of a gale; the generator's maximum.
pub const GALE_PERMILLE: u64 = 1000;

fn roll(window: u64) -> u64 {
    let mut v = window.wrapping_add(0x9E37_79B9_7F4A_7C15);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (v ^ (v >> 31)) % 10_000
}

/// Wind strength at game time `ms`, in thousandths of the peak: a quarter of the
/// windows are calm, over half normal and one in five a gale.
pub fn wind_permille(ms: u64) -> u64 {
    match roll(ms / WINDOW_MS) {
        0..2500 => CALM_PERMILLE,
        2500..8000 => NORMAL_PERMILLE,
        _ => GALE_PERMILLE,
    }
}
