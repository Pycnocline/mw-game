//! Day-night cycle: pure functions from a time of day to sky and light values.
//! Colours are display-space (sRGB-encoded) RGB in 0..=1; the backend converts
//! them for the render target.

use super::mood::Mood;
use mw_world::environment::EnvironmentView;
use std::f32::consts::TAU;

/// Position in the day, `0.0` = midnight, `0.25` = sunrise, `0.5` = noon.
#[derive(Clone, Copy, Debug)]
pub struct DayCycle(pub f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyState {
    /// Unit vector pointing towards the sun, Y up.
    pub sun_dir: [f32; 3],
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub fog: [f32; 3],
    /// Multiplier for skylight, `MIN_SKYLIGHT..=1`.
    pub daylight: f32,
    /// Warmth of the sun near the horizon, 0..=1.
    pub dusk: f32,
    /// 云把太阳遮住多少，0 晴，1 全阴。
    pub overcast: f32,
    /// 露天的地面有多湿，0 干，1 湿透。
    pub wet: f32,
    /// 雷暴的阴沉程度，0..1。
    pub storm: f32,
    /// 这一天的天色，只有最高档用。
    pub mood: Mood,
}

pub const MIN_SKYLIGHT: f32 = 0.2;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl DayCycle {
    pub fn new(time: f32) -> Self {
        Self(time.rem_euclid(1.))
    }

    /// Build a day cycle position from a read-only [`EnvironmentView`].
    pub fn from_environment(view: &EnvironmentView) -> Self {
        let denom = view.day_length_ms.max(1) as f64;
        Self::new((view.phase_ms as f64 / denom) as f32)
    }

    pub fn state(self) -> SkyState {
        let angle = (self.0 - 0.25) * TAU;
        let sun = [angle.cos() * 0.9, angle.sin(), angle.cos() * 0.44];
        let len = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
        let sun_dir = sun.map(|v| v / len);
        let h = sun_dir[1];
        let day = smooth(-0.12, 0.25, h);
        let dusk = (1. - smooth(0., 0.35, h.abs())) * smooth(-0.3, -0.05, h);
        let night_top = [0.008, 0.015, 0.05];
        let day_top = [0.12, 0.30, 0.70];
        let night_low = [0.02, 0.03, 0.08];
        let day_low = [0.55, 0.72, 0.92];
        let warm = [0.95, 0.45, 0.25];
        let zenith = mix(night_top, day_top, day);
        let horizon = mix(mix(night_low, day_low, day), warm, dusk * 0.6);
        let fog = mix(horizon, zenith, 0.15);
        SkyState {
            sun_dir,
            zenith,
            horizon,
            fog,
            daylight: MIN_SKYLIGHT + (1. - MIN_SKYLIGHT) * day,
            dusk,
            overcast: 0.,
            wet: 0.,
            storm: 0.,
            mood: Mood::PLAIN,
        }
    }
}

/// Linear fog amount for a distance; 0 up to `start`, 1 at `end` and beyond.
pub fn fog_amount(distance: f32, start: f32, end: f32) -> f32 {
    smooth(start, end, distance)
}

/// 影响画面的天气，各项都能取中间值，换天气时可以慢慢过渡。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    /// 天光扣减，0..=1。
    pub gloom: f32,
    /// 雨的大小，0..=1。
    pub rain: f32,
    /// 雷暴的阴沉程度，0..=1。
    pub storm: f32,
    /// 地面的湿润，0..=1。下雨很快打湿，雨停后慢慢晾干。
    pub wet: f32,
}

impl Weather {
    /// 天气从晴到最大雨要过渡的秒数。
    const TURN: f32 = 8.;
    /// 地面从干到湿透、从湿透到晾干的秒数。
    const SOAK: f32 = 45.;
    const DRY: f32 = 300.;

    /// 环境快照对应的天气，不带过渡。
    pub fn of(view: &EnvironmentView) -> Self {
        Self {
            gloom: f32::from(view.sky_light_penalty.min(15)) / 15.,
            rain: f32::from(view.precipitation.min(100)) / 100.,
            storm: f32::from(u8::from(view.thunder)),
            wet: f32::from(view.wetness.min(100)) / 100.,
        }
    }

    /// 用 `dt` 秒向 `goal` 靠近，速度固定，不会越过。
    #[must_use]
    pub fn toward(self, goal: Self, dt: f32) -> Self {
        let step = (dt / Self::TURN).max(0.);
        let (dry, soak) = ((dt / Self::DRY).max(0.), (dt / Self::SOAK).max(0.));
        let near = |a: f32, b: f32| a + (b - a).clamp(-step, step);
        Self {
            gloom: near(self.gloom, goal.gloom),
            rain: near(self.rain, goal.rain),
            storm: near(self.storm, goal.storm),
            wet: (self.wet + (goal.wet - self.wet).clamp(-dry, soak)).clamp(0., 1.),
        }
    }
}

impl SkyState {
    /// 按环境快照算天空颜色和天光，天气立即到位。
    pub fn from_environment(view: &EnvironmentView) -> Self {
        Self::with_weather(view, Weather::of(view))
    }

    /// 时刻取自快照，天气用给定的（过渡中的）值：阴雨压暗天光、收掉晚霞、天空转灰。
    pub fn with_weather(view: &EnvironmentView, w: Weather) -> Self {
        let cycle = DayCycle::from_environment(view);
        let mut sky = cycle.state();
        sky.mood = Mood::at(view.day_index, cycle.0);
        sky.wet = w.wet;
        let overcast = w.gloom.max(w.rain * 0.7);
        if overcast > 0. || w.storm > 0. {
            let dark = 1. - w.storm * 0.2;
            sky.daylight = (sky.daylight * (1. - w.gloom * 0.85) * dark).max(MIN_SKYLIGHT);
            // 雨天的云盖满天，几乎看不到蓝色；夜里的云不能比夜空亮。
            let tint = (overcast * 2. + w.storm * 0.15).min(0.92);
            sky.overcast = tint / 0.92;
            sky.storm = w.storm;
            sky.dusk *= 1. - sky.overcast * 0.9;
            let day = smooth(-0.12, 0.25, sky.sun_dir[1]) * 0.9 + 0.1;
            let low = mix([0.54, 0.58, 0.63], [0.30, 0.33, 0.38], w.storm).map(|v| v * day);
            let top = mix([0.36, 0.40, 0.46], [0.17, 0.19, 0.24], w.storm).map(|v| v * day);
            let dim = (1. - w.gloom * 0.45) * dark;
            sky.zenith = mix(sky.zenith, top, tint).map(|v| v * dim);
            sky.horizon = mix(sky.horizon, low, tint).map(|v| v * dim);
            // 刚起云时雾色从晴天的配比慢慢换过来，不跳变。
            let grey = (overcast.max(w.storm) * 5.).min(1.);
            sky.fog = mix(sky.horizon, sky.zenith, 0.15 + 0.05 * grey);
        }
        sky
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_bright_and_midnight_dark() {
        let noon = DayCycle::new(0.5).state();
        let night = DayCycle::new(0.0).state();
        assert!(noon.sun_dir[1] > 0.99 && night.sun_dir[1] < -0.99);
        assert_eq!(noon.daylight, 1.);
        assert!((night.daylight - MIN_SKYLIGHT).abs() < 1e-6);
        assert!(noon.horizon[2] > night.horizon[2]);
    }

    #[test]
    fn sunrise_is_warm_and_time_wraps() {
        let rise = DayCycle::new(0.25).state();
        assert!(rise.dusk > 0.9 && rise.horizon[0] > rise.horizon[2]);
        let a = DayCycle::new(1.5).state();
        let b = DayCycle::new(0.5).state();
        assert_eq!(a, b);
    }

    #[test]
    fn sun_direction_is_unit_length() {
        for i in 0..24 {
            let d = DayCycle::new(i as f32 / 24.).state().sun_dir;
            assert!((d.iter().map(|v| v * v).sum::<f32>() - 1.).abs() < 1e-5);
        }
    }

    #[test]
    fn fog_ramps_between_bounds() {
        assert_eq!(fog_amount(10., 20., 80.), 0.);
        assert_eq!(fog_amount(100., 20., 80.), 1.);
        assert!((fog_amount(50., 20., 80.) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn environment_sky_matches_clear_and_darkens_for_rain_and_thunder() {
        use mw_world::environment::{
            Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_RAIN, WEATHER_THUNDER,
        };
        let reg = WeatherRegistry::new();
        let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
        env.set_time_of_day(TimeOfDay::Noon.phase_ms(DEFAULT_DAY_MS));
        let clear_view = env.view(&reg);
        let clear = SkyState::from_environment(&clear_view);
        assert_eq!(clear, DayCycle::new(0.5).state());

        env.set_weather(WEATHER_RAIN, &reg).unwrap();
        let rain = SkyState::from_environment(&env.view(&reg));
        assert!(rain.daylight < clear.daylight);
        assert!(rain.zenith[2] < clear.zenith[2]);

        env.set_weather(WEATHER_THUNDER, &reg).unwrap();
        let thunder = SkyState::from_environment(&env.view(&reg));
        assert!(thunder.daylight < rain.daylight);
        assert!(thunder.daylight >= MIN_SKYLIGHT);
        assert!(thunder.zenith[2] < rain.zenith[2]);
    }

    #[test]
    fn weather_turns_gradually_and_arrives_exactly() {
        let goal = Weather {
            gloom: 0.4,
            rain: 1.,
            storm: 1.,
            wet: 0.,
        };
        let mut w = Weather::default();
        let mut last = w;
        for _ in 0..(Weather::TURN * 60.) as usize + 1 {
            w = w.toward(goal, 1. / 60.);
            assert!(w.rain - last.rain < 0.01 && w.rain >= last.rain);
            last = w;
        }
        assert_eq!(w, goal);
        assert_eq!(w.toward(Weather::default(), 1e3), Weather::default());
    }

    #[test]
    fn the_ground_soaks_fast_and_dries_slowly() {
        let rain = Weather {
            rain: 1.,
            wet: 1.,
            ..Weather::default()
        };
        let soaked = Weather::default().toward(rain, Weather::SOAK);
        assert_eq!(soaked.wet, 1.);
        let later = soaked.toward(Weather::default(), Weather::SOAK);
        assert!(later.rain == 0. && later.wet > 0.8);
        assert_eq!(later.toward(Weather::default(), Weather::DRY).wet, 0.);
        assert_eq!(soaked.toward(Weather::default(), -1.), soaked);
    }
}
