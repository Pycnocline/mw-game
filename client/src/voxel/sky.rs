//! Day-night cycle: pure functions from a time of day to sky and light values.
//! Colours are display-space (sRGB-encoded) RGB in 0..=1; the backend converts
//! them for the render target.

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
        }
    }
}

/// Linear fog amount for a distance; 0 up to `start`, 1 at `end` and beyond.
pub fn fog_amount(distance: f32, start: f32, end: f32) -> f32 {
    smooth(start, end, distance)
}

impl SkyState {
    /// Compute sky colours and daylight multiplier from an [`EnvironmentView`],
    /// applying `sky_light_penalty` and overcast/rain/thunder darkening.
    pub fn from_environment(view: &EnvironmentView) -> Self {
        let mut sky = DayCycle::from_environment(view).state();
        let penalty = (view.sky_light_penalty.min(15) as f32) / 15.0;
        let rain = (view.precipitation.min(100) as f32) / 100.0;
        let overcast = penalty.max(rain * 0.7);
        if overcast > 0.0 || view.thunder {
            let thunder_dim = if view.thunder { 0.80 } else { 1.0 };
            let light_scale = (1.0 - penalty * 0.85) * thunder_dim;
            sky.daylight = (sky.daylight * light_scale).max(MIN_SKYLIGHT);
            sky.dusk *= 1.0 - overcast * 0.8;
            let grey = [0.22, 0.25, 0.30];
            let storm_grey = [0.10, 0.12, 0.16];
            let target = if view.thunder { storm_grey } else { grey };
            let tint = (overcast * 0.85 + if view.thunder { 0.15 } else { 0.0 }).clamp(0.0, 0.92);
            let dim = (1.0 - penalty * 0.45) * thunder_dim;
            sky.zenith = mix(sky.zenith, target, tint).map(|v| v * dim);
            sky.horizon = mix(sky.horizon, target, tint * 0.85).map(|v| v * dim);
            sky.fog = mix(sky.horizon, sky.zenith, 0.2);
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
}
