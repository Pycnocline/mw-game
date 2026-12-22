//! 开局一段晴天，之后是种子 5 的第一场雨。小麦每阶段需要 9091 毫秒。
//! 期望值沿用旧单机实现的手算结果，现在由 `mw-mod-farm` 按读数结算。
use super::support::{field, Field, POS};
use crate::packs::farm_site::pos_of;
use mw_crops::{Block as CropBlock, PlotState};
use mw_world::environment::{
    natural_span, Environment, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_CLEAR, WEATHER_RAIN,
};

const SEED: i64 = 5;

/// 第一场雨的首毫秒与雨停的首毫秒。
fn first_rain() -> (u64, u64) {
    let start = natural_span(SEED as u64, 0).until_ms;
    let mut end = start;
    while natural_span(SEED as u64, end).id != WEATHER_CLEAR {
        end = natural_span(SEED as u64, end).until_ms;
    }
    (start, end)
}

fn grow(f: &mut Field, view_ms: u64, to: u64, irrigation: bool, manual_rain: bool) {
    let registry = WeatherRegistry::new();
    let mut world = Environment::new(DEFAULT_DAY_MS).unwrap();
    world.advance_to(view_ms, SEED as u64, &registry);
    if manual_rain {
        world.set_weather(WEATHER_RAIN, &registry).unwrap();
    }
    f.site.refresh_env(SEED, &registry, &world.view(&registry));
    f.site.set(POS, irrigation, irrigation, 0);
    f.farm.advance(to);
}

#[test]
fn rain_starts_at_the_boundary_even_after_a_dry_save() {
    let (rain, _) = first_rain();
    let mut cell = field(0, None);
    grow(&mut cell, 0, rain - 1, false, false);
    assert_eq!(cell.state(), PlotState::Blocked(CropBlock::Dry));
    assert_eq!(cell.cell().nutrient, 100);
    let mut cell = cell.reload();
    grow(&mut cell, rain - 1, rain, false, false);
    assert_eq!(
        cell.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: rain + 9_091
        }
    );
    assert_eq!(cell.cell().nutrient, 99);
    let once = cell.bytes();
    grow(&mut cell, rain, rain, false, false);
    assert_eq!(cell.bytes(), once);
    let mut one = field(0, None);
    grow(&mut one, 0, rain, false, false);
    assert_eq!(cell.bytes(), one.bytes());
}

#[test]
fn skipped_rain_between_clear_skies_matches_frames_and_returning_to_a_chunk() {
    let (rain, dry) = first_rain();
    let later = dry + 5_000;
    let mut one = field(10, None);
    grow(&mut one, 10, later, false, false);
    assert_eq!(one.state(), PlotState::Mature);
    assert_eq!(one.cell().nutrient, 96);
    let mut sliced = field(10, None);
    let mut start = 10;
    for end in [
        321,
        rain - 1,
        rain,
        rain + 5_000,
        rain + 9_091,
        rain + 20_123,
        dry - 1,
        dry,
        later,
    ] {
        grow(&mut sliced, start, end, false, false);
        sliced = sliced.reload();
        start = end;
    }
    assert_eq!(sliced.bytes(), one.bytes());
    let mut away = field(10, None);
    grow(&mut away, 10, 345, false, false);
    let mut away = away.reload();
    grow(&mut away, later, later, false, false);
    assert_eq!(away.bytes(), one.bytes());
}

#[test]
fn stage_due_at_dry_boundary_waits_without_charging_nutrients() {
    let (_, dry) = first_rain();
    let start = dry - 2 * 9_091;
    let mut one = field(start, None);
    grow(&mut one, start, dry + 5_000, false, false);
    assert_eq!(one.state(), PlotState::Blocked(CropBlock::Dry));
    assert_eq!(one.cell().stage, 2);
    assert_eq!(one.cell().nutrient, 98);
    let mut sliced = field(start, None);
    grow(&mut sliced, start, dry - 1, false, false);
    grow(&mut sliced, dry - 1, dry, false, false);
    grow(&mut sliced, dry, dry + 5_000, false, false);
    assert_eq!(sliced.bytes(), one.bytes());
}

#[test]
fn irrigation_and_explicit_weather_do_not_rewrite_past_windows() {
    let mut irrigated = field(0, None);
    grow(&mut irrigated, 0, 40_000, true, false);
    assert_eq!(irrigated.state(), PlotState::Mature);
    let mut rain = field(0, None);
    grow(&mut rain, 20_000, 25_000, false, true);
    assert_eq!(
        rain.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 29_091
        }
    );
    let mut last = field(u64::MAX - 3, None);
    grow(&mut last, u64::MAX - 3, u64::MAX, false, true);
    let before = last.bytes();
    let mut restored = last.reload();
    grow(&mut restored, u64::MAX, u64::MAX, false, true);
    assert_eq!(restored.bytes(), before);
    assert!(restored.farm.cell_at(pos_of(POS)).is_some());
}
