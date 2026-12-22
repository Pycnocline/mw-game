//! 天气音效：下雨时持续补播雨点，雷暴时按模拟时钟确定地打雷。
//!
//! 只读环境快照。雷声时刻由模拟毫秒和窗口序号决定，同一局任何时候读到
//! 同一个窗口都得到同一声雷，不依赖帧率。

use mw_audio::{Cue, Sound};
use mw_world::environment::EnvironmentView;
use mw_world::Precipitation;

/// 两段雨声的间隔（毫秒）：默认包的雨声长 3.5 秒，首尾各淡 0.5 秒，叠着接上不断档。
const RAIN_CLIP_MS: f32 = 3_000.0;
/// 打雷窗口（毫秒）：每个雷暴窗口至多一声雷。
const THUNDER_WINDOW_MS: u64 = 20_000;
/// 窗口内雷声的最早时刻（毫秒）。
const THUNDER_MIN_MS: u64 = 2_000;
/// 窗口内雷声时刻的跨度（毫秒）。
const THUNDER_SPAN_MS: u64 = 15_000;

/// 整数哈希（SplitMix64 的一步），给窗口序号定雷声时刻与音量。
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 窗口 `w` 里雷声的绝对模拟时刻与音量（0.5..=1.0）。
fn strike(w: u64) -> (u64, f32) {
    let h = mix(w);
    let at = w * THUNDER_WINDOW_MS + THUNDER_MIN_MS + h % THUNDER_SPAN_MS;
    (at, 0.5 + (h >> 32) as f32 / u32::MAX as f32 * 0.5)
}

/// 天气音效的跨帧状态。
#[derive(Default)]
pub struct WeatherSound {
    rain_left_ms: f32,
    last_sim_ms: Option<u64>,
}

impl WeatherSound {
    /// 同 [`Self::update`]，但听者所在处下雪或什么都不下时没有雨点声；雷声照旧。
    pub fn update_at(&mut self, env: &EnvironmentView, here: Precipitation, dt: f32) -> Vec<Cue> {
        let mut heard = env.clone();
        if here != Precipitation::Rain {
            heard.precipitation = 0;
        }
        self.update(&heard, dt)
    }

    /// 推进一帧，返回这一帧该播的声音。`dt` 为帧时间（秒）。
    pub fn update(&mut self, env: &EnvironmentView, dt: f32) -> Vec<Cue> {
        let mut cues = Vec::new();
        self.rain_left_ms -= dt * 1000.0;
        if env.precipitation == 0 {
            self.rain_left_ms = 0.0;
        } else if self.rain_left_ms <= 0.0 {
            self.rain_left_ms += RAIN_CLIP_MS;
            let vol = (f32::from(env.precipitation) / 100.0).clamp(0.0, 1.0);
            cues.push(Cue::new(Sound::Rain).volume(0.2 + 0.6 * vol));
        }
        if let Some(last) = self.last_sim_ms {
            if env.thunder && env.sim_ms > last {
                let (at, vol) = strike(env.sim_ms / THUNDER_WINDOW_MS);
                if last < at && at <= env.sim_ms {
                    cues.push(Cue::new(Sound::Thunder).volume(vol));
                }
            }
        }
        self.last_sim_ms = Some(env.sim_ms);
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(sim_ms: u64, precipitation: u8, thunder: bool) -> EnvironmentView {
        EnvironmentView {
            sim_ms,
            day_index: 0,
            phase_ms: 0,
            day_length_ms: 600_000,
            is_night: false,
            weather: "base:clear".into(),
            sky_light_penalty: 0,
            precipitation,
            wetness: 0,
            thunder,
            allow_sleep: false,
        }
    }

    #[test]
    fn clear_weather_is_silent() {
        let mut w = WeatherSound::default();
        for i in 0..600 {
            assert!(w.update(&env(i * 16, 0, false), 0.016).is_empty());
        }
    }

    #[test]
    fn rain_repeats_about_every_clip_length_scaled_by_intensity() {
        let mut w = WeatherSound::default();
        let (mut n, mut quiet, mut loud) = (0, 1.0f32, 0.0f32);
        for i in 0..625 {
            for c in w.update(&env(i * 16, 20, false), 0.016) {
                assert_eq!(c.sound, Sound::Rain);
                n += 1;
                quiet = quiet.min(c.volume);
            }
        }
        assert_eq!(n, 4, "10 秒接 4 段雨声");
        let mut w = WeatherSound::default();
        for c in w.update(&env(0, 100, false), 0.016) {
            loud = loud.max(c.volume);
        }
        assert!(loud > quiet);
    }

    #[test]
    fn thunder_fires_once_per_window_regardless_of_frame_rate() {
        let count = |step: u64| {
            let mut w = WeatherSound::default();
            let (mut n, mut t) = (0, 0u64);
            while t < THUNDER_WINDOW_MS * 5 {
                n += w
                    .update(&env(t, 0, true), 0.0)
                    .iter()
                    .filter(|c| c.sound == Sound::Thunder)
                    .count();
                t += step;
            }
            n
        };
        assert_eq!(count(16), 5);
        assert_eq!(count(700), 5);
        let (at, vol) = strike(3);
        assert!((3 * THUNDER_WINDOW_MS..4 * THUNDER_WINDOW_MS).contains(&at));
        assert!((0.5..=1.0).contains(&vol));
    }

    #[test]
    fn no_thunder_without_a_storm_or_after_a_time_jump_backwards() {
        let mut w = WeatherSound::default();
        for t in (0..60_000).step_by(100) {
            assert!(w
                .update(&env(t, 50, false), 0.0)
                .iter()
                .all(|c| c.sound != Sound::Thunder));
        }
        w.update(&env(50_000, 0, true), 0.0);
        assert!(w.update(&env(10_000, 0, true), 0.0).is_empty());
    }
}
