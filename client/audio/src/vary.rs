//! 让重复的声音不单调、成片的声音不爆：随机音高与音量、同类限量、默认听距。

use crate::Sound;

/// 同一类声音（`step`、`break`……）同时最多几个。
pub(crate) const MAX_PER_FAMILY: usize = 4;
/// 音高随机幅度（比例）与音量最多压低多少（比例）。
const PITCH_JITTER: f32 = 0.06;
const VOLUME_JITTER: f32 = 0.2;

/// 音效名的类别：第一个点之前的部分。
pub(crate) fn family(key: &str) -> &str {
    key.split_once('.').map_or(key, |(head, _)| head)
}

/// 整数哈希（SplitMix64 的一步）：同一序号总得到同一个随机数，测试可复现。
pub(crate) fn hash(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 这一类声音在混音器里占位多久（毫秒）。
pub(crate) fn voice_ms(family: &str) -> u64 {
    match family {
        "thunder" => 5_000,
        "bell" => 4_000,
        "blast" => 1_500,
        "death" | "break" => 600,
        "click" => 120,
        _ => 300,
    }
}

/// 同名声音的最短间隔（毫秒）：连炸间隔开一些，界面音按语义缩短避免阻塞交互。
pub(crate) fn cooldown_ms(key: &str) -> u32 {
    match key {
        "click.tick" => 45,
        "click.denied" => 120,
        _ => match family(key) {
            "blast" => 180,
            "click" => 50,
            _ => crate::mixer::DEFAULT_COOLDOWN_MS,
        },
    }
}

/// 返回 `(音量系数, 音高系数)`。旋律性的和界面的声音保持原样。
pub(crate) fn jitter(family: &str, seed: u64) -> (f32, f32) {
    if matches!(family, "click" | "horn" | "bell" | "rain" | "turbine") {
        return (1.0, 1.0);
    }
    let h = hash(seed);
    let unit = |bits: u64| (bits & 0xFFFF) as f32 / 65_535.0;
    let pitch = 1.0 + (unit(h) * 2.0 - 1.0) * PITCH_JITTER;
    (1.0 - unit(h >> 16) * VOLUME_JITTER, pitch)
}

/// 内置音效的默认听距（格）；`None` 表示不随距离衰减（雨雷、界面，蜂鸣器和汽轮机自己算过了）。
pub(crate) fn default_distance(sound: Sound) -> Option<f32> {
    match sound {
        Sound::Step(_) | Sound::Swim => Some(16.0),
        Sound::Dig(_) | Sound::Break(_) | Sound::Place(_) | Sound::Splash | Sound::SplashOut => {
            Some(24.0)
        }
        Sound::Bell => Some(96.0),
        Sound::Blast | Sound::BlastFar => Some(256.0),
        _ => None,
    }
}
