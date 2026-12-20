//! 种子 5 的头三个窗口为晴、雨、晴。小麦每阶段需要 9091 毫秒。
use super::{rain_window, CropBlock, PlotCell};
use crate::packs::farm_data::WHEAT_CROP_JSON;
use crate::packs::farm_save::{decode_plots, encode_plots};
use mw_crops::{CropTable, Plot, PlotEnv, PlotState, Soil, WILD_TRAITS};
use mw_genome::Climate;
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_RAIN};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const SEED: i64 = 5;

fn field(planted: u64) -> PlotCell {
    PlotCell {
        plot: Some(Plot::plant(0, WILD_TRAITS, planted)),
        soil: Soil { nutrient: 100 },
        water: None,
    }
}

fn grow(cell: &mut PlotCell, view_ms: u64, to: u64, irrigation: bool, manual_rain: bool) {
    let crops = CropTable::from_json(WHEAT_CROP_JSON).unwrap();
    let registry = WeatherRegistry::new();
    let mut world = Environment::new(DEFAULT_DAY_MS).unwrap();
    world.advance_to(view_ms, SEED as u64, &registry);
    if manual_rain {
        world.set_weather(WEATHER_RAIN, &registry).unwrap();
    }
    let env = PlotEnv {
        climate: Climate { temp: 2, humid: 1 },
        watered: irrigation,
        below2: None,
    };
    let view = world.view(&registry);
    cell.plot
        .as_mut()
        .unwrap()
        .advance_with_rain(to, &crops, &mut cell.soil, &env, 100, |at| {
            rain_window(&registry, SEED, &view, at)
        });
}

fn reload(cell: PlotCell) -> PlotCell {
    let at = BlockPos::new(-2, 4, 9);
    let data = encode_plots(&BTreeMap::from([(at, cell)]));
    decode_plots(&data).unwrap().remove(&at).unwrap()
}

#[test]
fn rain_starts_at_the_boundary_even_after_a_dry_save() {
    let mut cell = field(0);
    grow(&mut cell, 0, 59_999, false, false);
    assert_eq!(
        cell.plot.as_ref().unwrap().state(),
        PlotState::Blocked(CropBlock::Dry)
    );
    assert_eq!(cell.soil.nutrient, 100);
    let mut cell = reload(cell);
    grow(&mut cell, 59_999, 60_000, false, false);
    assert_eq!(
        cell.plot.as_ref().unwrap().state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 69_091
        }
    );
    assert_eq!(cell.soil.nutrient, 99);
    let once = cell.clone();
    grow(&mut cell, 60_000, 60_000, false, false);
    assert_eq!(cell, once);
    let mut one = field(0);
    grow(&mut one, 0, 60_000, false, false);
    assert_eq!(cell, one);
}

#[test]
fn skipped_rain_between_clear_skies_matches_frames_and_returning_to_a_chunk() {
    let mut one = field(10);
    grow(&mut one, 10, 125_000, false, false);
    assert_eq!(one.plot.as_ref().unwrap().state(), PlotState::Mature);
    assert_eq!(one.soil.nutrient, 96);
    let mut sliced = field(10);
    let mut start = 10;
    for end in [
        321, 59_999, 60_000, 65_000, 69_091, 80_123, 119_999, 120_000, 125_000,
    ] {
        grow(&mut sliced, start, end, false, false);
        sliced = reload(sliced);
        start = end;
    }
    assert_eq!(sliced, one);
    let mut away = field(10);
    grow(&mut away, 10, 345, false, false);
    let mut away = reload(away);
    grow(&mut away, 125_000, 125_000, false, false);
    assert_eq!(away, one);
}

#[test]
fn stage_due_at_dry_boundary_waits_without_charging_nutrients() {
    let mut one = field(101_818);
    grow(&mut one, 101_818, 125_000, false, false);
    let plot = one.plot.as_ref().unwrap();
    assert_eq!(plot.state(), PlotState::Blocked(CropBlock::Dry));
    assert_eq!(plot.started_stage(), 2);
    assert_eq!(one.soil.nutrient, 98);
    let mut sliced = field(101_818);
    grow(&mut sliced, 101_818, 119_999, false, false);
    grow(&mut sliced, 119_999, 120_000, false, false);
    grow(&mut sliced, 120_000, 125_000, false, false);
    assert_eq!(sliced, one);
}

#[test]
fn irrigation_and_explicit_weather_do_not_rewrite_past_windows() {
    let mut irrigated = field(0);
    grow(&mut irrigated, 0, 40_000, true, false);
    assert_eq!(irrigated.plot.as_ref().unwrap().state(), PlotState::Mature);
    let mut rain = field(0);
    grow(&mut rain, 20_000, 25_000, false, true);
    assert_eq!(
        rain.plot.as_ref().unwrap().state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 29_091
        }
    );
    let mut last = field(u64::MAX - 3);
    grow(&mut last, u64::MAX - 3, u64::MAX, false, true);
    let mut restored = reload(last.clone());
    grow(&mut restored, u64::MAX, u64::MAX, false, true);
    assert_eq!(restored, last);
}
