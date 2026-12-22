//! 自然天气的长短周期：降雨与雷暴各走一条时间线，长度由世界种子决定。
//!
//! 结果只取决于种子与时刻，与推进步长无关。时间按固定长度分段，每段从无雨
//! 开始依次抽取间隔与持续时长，查询任意时刻只需走完所在段内的少数几步。

use super::{WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER};

/// 两场雨（或两次雷暴）之间的间隔范围：10 到 150 分钟。
pub const WEATHER_GAP_MS: (u64, u64) = (600_000, 9_000_000);
/// 一场雨的持续范围：10 到 20 分钟。
pub const RAIN_SPELL_MS: (u64, u64) = (600_000, 1_200_000);
/// 一次雷暴的持续范围：3 到 13 分钟；只有与降雨重叠时才打雷。
pub const THUNDER_SPELL_MS: (u64, u64) = (180_000, 780_000);

/// 抽取分段长度：100 个默认昼夜。
const EPOCH_MS: u64 = 120_000_000;
const RAIN_SALT: u64 = 0x5241_494E;
const THUNDER_SALT: u64 = 0x5448_4E44;

/// 一段不变的自然天气。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherSpan {
    /// 内置天气标识。
    pub id: &'static str,
    /// 本段第一毫秒。
    pub from_ms: u64,
    /// 本段之后的第一毫秒。
    pub until_ms: u64,
}

/// `at_ms` 时刻的自然天气及其起止。
pub fn natural_span(seed: u64, at_ms: u64) -> WeatherSpan {
    let (raining, mut from_ms, mut until_ms) = spell(seed ^ RAIN_SALT, at_ms, RAIN_SPELL_MS);
    let mut id = WEATHER_CLEAR;
    if raining {
        let (thunder, from, until) = spell(seed ^ THUNDER_SALT, at_ms, THUNDER_SPELL_MS);
        id = if thunder {
            WEATHER_THUNDER
        } else {
            WEATHER_RAIN
        };
        from_ms = from_ms.max(from);
        until_ms = until_ms.min(until);
    }
    WeatherSpan {
        id,
        from_ms,
        until_ms,
    }
}

/// 一条时间线在 `at_ms` 是否处于持续期，以及所在区间的起止。
fn spell(seed: u64, at_ms: u64, lasting: (u64, u64)) -> (bool, u64, u64) {
    let epoch = at_ms / EPOCH_MS;
    let mut from = epoch * EPOCH_MS;
    let end = from.saturating_add(EPOCH_MS);
    let key = splitmix64(seed ^ splitmix64(epoch));
    for step in 0u64.. {
        let active = step % 2 == 1;
        let (min, max) = if active { lasting } else { WEATHER_GAP_MS };
        let length = min + splitmix64(key ^ splitmix64(step)) % (max - min + 1);
        let until = from.saturating_add(length).min(end);
        if at_ms < until || until == end {
            return (active, from, until);
        }
        from = until;
    }
    unreachable!("每步至少前进一个最短间隔")
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
