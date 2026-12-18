#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wind {
    Calm,
    Normal,
    Gale,
}

pub const WEATHER_WINDOW_MS: u64 = 300_000;

fn roll(seed: u64, now_ms: u64, salt: u64) -> u64 {
    let mut v = seed ^ (now_ms / WEATHER_WINDOW_MS).wrapping_mul(0x9E3779B97F4A7C15) ^ salt;
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D049BB133111EB);
    (v ^ (v >> 31)) % 10_000
}

pub fn wind_at(seed: u64, now_ms: u64) -> Wind {
    match roll(seed, now_ms, 0x7165_1234) {
        0..2500 => Wind::Calm,
        2500..8000 => Wind::Normal,
        _ => Wind::Gale,
    }
}
pub fn raining_at(seed: u64, now_ms: u64) -> bool {
    roll(seed, now_ms, 0x8674_2125) < 2_000
}
