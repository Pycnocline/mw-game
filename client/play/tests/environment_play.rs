//! 客户端世界时间、天气确定性推进、持久化与睡觉重生点测试。

use glam::Vec3;
use mw_play::{TimeOfDay, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::environment::{
    Environment, WeatherRegistry, WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER, WEATHER_WINDOW_MS,
};
use mw_world::BlockPos;
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-env-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn time_set_and_freeze_do_not_change_sim_ms() {
    let mut g = VoxelGame::new(42, cfg()).unwrap();
    let out = g.frame(&FrameInput::default(), 0.05);
    assert_eq!(out.environment.sim_ms, 50);

    let before_sim = g.environment_view().sim_ms;
    g.set_time_of_day(TimeOfDay::Midnight);
    assert_eq!(g.environment_view().sim_ms, before_sim);
    assert!(g.environment_view().is_night);

    g.set_time_hours(12.0);
    assert_eq!(g.environment_view().sim_ms, before_sim);
    assert!(!g.environment_view().is_night);

    let frozen_phase = g.environment_view().phase_ms;
    g.set_time_frozen(true);
    let after = g.frame(&FrameInput::default(), 0.1);
    assert_eq!(after.environment.sim_ms, before_sim + 100);
    assert_eq!(after.environment.phase_ms, frozen_phase);
    assert_eq!(g.environment_view().phase_ms, frozen_phase);

    g.set_time_frozen(false);
    let resumed = g.frame(&FrameInput::default(), 0.1);
    assert_eq!(resumed.environment.sim_ms, before_sim + 200);
    assert_eq!(
        resumed.environment.phase_ms,
        (frozen_phase + 100) % resumed.environment.day_length_ms
    );
}

#[test]
fn weather_advances_deterministically_and_persists_across_reopen() {
    let d = temp_dir("persist");
    let seed = 2026i64;
    let reg = WeatherRegistry::new();
    let saved_view = {
        let mut g = VoxelGame::open(Some(d.clone()), seed, cfg()).unwrap();
        // 推进超过一个天气窗口（60,000 ms），验证结果与纯 Environment 一致。
        for _ in 0..650 {
            g.frame(&FrameInput::default(), 0.1);
        }
        let view = g.environment_view();
        assert!(view.sim_ms >= WEATHER_WINDOW_MS);

        let mut expected = Environment::new(view.day_length_ms).unwrap();
        expected.advance_to(view.sim_ms, seed as u64, &reg);
        assert_eq!(view.weather, expected.weather());

        // 手工切换为雨天并存档，验证重开后完整恢复。
        assert_eq!(g.set_weather("rain").unwrap(), WEATHER_RAIN);
        g.set_time_of_day(TimeOfDay::Sunset);
        let view = g.environment_view();
        g.save().unwrap();
        view
    };

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    let loaded = reopened.environment_view();
    assert_eq!(loaded.sim_ms, saved_view.sim_ms);
    assert_eq!(loaded.phase_ms, saved_view.phase_ms);
    assert_eq!(loaded.weather, WEATHER_RAIN);
    assert_eq!(loaded.sky_light_penalty, saved_view.sky_light_penalty);
    assert_eq!(loaded.precipitation, saved_view.precipitation);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sleep_advances_to_dawn_sets_respawn_and_rejects_clear_day() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let bed = BlockPos::new(10, 64, -5);
    let expected_respawn = Vec3::new(10.5, 65.0, -4.5);
    let initial_spawn = g.respawn_point();

    g.frame(&FrameInput::default(), 0.05);
    let sim_before = g.environment_view().sim_ms;

    // 晴朗白天拒绝入睡，且不改动重生点与 sim_ms。
    assert_eq!(g.set_weather("clear").unwrap(), WEATHER_CLEAR);
    g.set_time_of_day(TimeOfDay::Noon);
    assert!(g.try_sleep_to_dawn(bed).is_err());
    assert_eq!(g.respawn_point(), initial_spawn);
    assert_eq!(g.environment_view().sim_ms, sim_before);

    // 夜晚允许入睡，推进至黎明并设置重生点，不改动 sim_ms。
    g.set_time_of_day(TimeOfDay::Night);
    let skipped = g.try_sleep_to_dawn(bed).unwrap();
    assert!(skipped > 0);
    let dawn = g.environment_view();
    assert_eq!(dawn.sim_ms, sim_before);
    assert_eq!(
        dawn.phase_ms,
        TimeOfDay::Sunrise.phase_ms(dawn.day_length_ms)
    );
    assert_eq!(g.respawn_point(), expected_respawn);

    // 雷暴白天同样允许入睡。
    let bed2 = BlockPos::new(-4, 70, 8);
    g.set_time_of_day(TimeOfDay::Noon);
    assert_eq!(g.set_weather("thunder").unwrap(), WEATHER_THUNDER);
    assert!(g.try_sleep_to_dawn(bed2).is_ok());
    let dawn2 = g.environment_view();
    assert_eq!(dawn2.sim_ms, sim_before);
    assert_eq!(
        dawn2.phase_ms,
        TimeOfDay::Sunrise.phase_ms(dawn2.day_length_ms)
    );
    assert_eq!(g.respawn_point(), Vec3::new(-3.5, 71.0, 8.5));
}
