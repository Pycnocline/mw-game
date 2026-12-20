//! 蒸汽锅炉玩法验收：读分片，驱动 `power_steam_boilers` 公开接口。
//! 期望值由登记册说明列手工推导：升温期平均产汽为额定的一半；
//! 满热度下每毫秒产汽 额定/1000 毫升，燃料按 毫热/毫秒 逐毫秒计。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_thermal::power_steam_boilers::*;
use mw_thermal::BoilerIo;

const GROUP: &str = "power-steam-boilers";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-steam-boilers/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(id: &str, key: &str) -> u64 {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].to_string().parse().unwrap()
}

fn plenty() -> BoilerIo {
    BoilerIo {
        water_ml_s: 10_000,
        steam_room_ml: 1_000_000,
        steam_wanted_ml_s: 10_000,
        fuel_mheat: u64::MAX / 4,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let cov = coverage(&shard(), &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
}

#[test]
fn shard_numbers_match_constants() {
    assert_eq!(
        num("base:steam_engine_t0", "steam_ml_per_unit"),
        STEAM_PER_UNIT_ML
    );
    assert_eq!(
        num("base:steam_engine_t0", "rated_units_s"),
        ENGINE_RATED_UNITS_S
    );
    assert_eq!(num("base:boiler_small_t0", "rated_steam_ml_s"), 20);
    assert_eq!(num("base:boiler_small_t0", "efficiency_pct"), 50);
    assert_eq!(num("base:boiler_small_t0", "warmup_s"), SMALL_WARMUP_S);
    assert_eq!(num("base:boiler_brick_controller_t2", "efficiency_pct"), 75);
    assert_eq!(num("base:boiler_brick_controller_t2", "boxes_min"), 2);
    assert_eq!(num("base:boiler_brick_controller_t2", "boxes_max"), 9);
    assert_eq!(
        num("base:boiler_firebox_t2", "steam_ml_s_at_full_heat"),
        BOX_STEAM_ML_S
    );
    assert_eq!(
        num("base:boiler_firebox_t2", "fuel_heat_power"),
        BOX_FUEL_POWER
    );
}

#[test]
fn engine_converts_four_ml_per_unit_and_caps_at_ten() {
    let mut e = steam_engine();
    // 1 秒、负载 10、蒸汽充足：10 单位 = 10000 毫单位，用汽 40 毫升。
    assert_eq!(run_engine(&mut e, 1_000, 10, 1_000), (10_000, 40));
    // 负载 25 也只出 10 单位/秒。
    assert_eq!(run_engine(&mut e, 1_000, 25, 1_000), (10_000, 40));
    // 蒸汽只有 20 毫升：5 单位。
    assert_eq!(run_engine(&mut e, 1_000, 10, 20), (5_000, 20));
    // 没有蒸汽没有输出。
    assert_eq!(run_engine(&mut e, 1_000, 10, 0), (0, 0));
    assert_eq!(units_from_steam(40), 10);
    assert_eq!(units_from_steam(3), 0);
}

#[test]
fn small_boiler_warms_for_100_seconds_then_runs_at_20_ml_s() {
    let mut b = new_small_boiler();
    let io = plenty();
    // 升温 100 秒：产汽平均为额定一半，20 × 100 / 2 = 1000 毫升；热度满。
    let a = b.advance(SMALL_WARMUP_S * 1_000, &io);
    assert_eq!(a.heat_ppm, 1_000_000);
    assert_eq!(a.steam_ml, 1_000);
    // 升温中途 50 秒只有 25% 热度。
    let mut half = new_small_boiler();
    let h = half.advance(50_000, &io);
    assert_eq!((h.heat_ppm, h.steam_ml), (500_000, 250));
    // 满热度 10 秒：200 毫升汽，水等量。
    let a = b.advance(10_000, &io);
    assert_eq!((a.steam_ml, a.water_used_ml), (200, 200));
}

#[test]
fn small_boiler_fuel_scales_with_efficiency_50() {
    let mut b = new_small_boiler();
    let io = plenty();
    b.advance(100_000, &io);
    // 满热度每秒 20 毫升，效率 50%：1 毫热出 0.001 毫升，故 20 毫升需 20000 毫热。
    let a = b.advance(1_000, &io);
    assert_eq!((a.steam_ml, a.fuel_used_mheat), (20, 20_000));
}

#[test]
fn brick_boiler_needs_two_to_nine_boxes_and_matching_tanks() {
    assert_eq!(new_brick_boiler(1, 1).unwrap_err(), BrickError::BoxCount);
    assert_eq!(new_brick_boiler(10, 10).unwrap_err(), BrickError::BoxCount);
    assert_eq!(
        new_brick_boiler(4, 3).unwrap_err(),
        BrickError::TankMismatch
    );
    assert_eq!(
        new_brick_boiler(4, 5).unwrap_err(),
        BrickError::TankMismatch
    );
    for n in 2..=9 {
        assert!(new_brick_boiler(n, n).is_ok(), "{n}");
    }
}

#[test]
fn brick_boiler_output_scales_with_boxes_at_75_percent() {
    assert_eq!(brick_rated_ml_s(2), 120);
    assert_eq!(brick_rated_ml_s(9), 540);
    assert_eq!(brick_fuel_power(2), 80);
    assert_eq!(brick_fuel_power(9), 360);
    let mut b = new_brick_boiler(2, 2).unwrap();
    let io = plenty();
    // 升温 100 秒：120 × 100 / 2 = 6000 毫升；燃料 80 × 100000 = 8000000 毫热。
    let a = b.advance(100_000, &io);
    assert_eq!((a.steam_ml, a.fuel_used_mheat), (6_000, 8_000_000));
    // 满热度 1 秒：120 毫升，效率 75%（1 毫热 0.0015 毫升）需 80000 毫热。
    let a = b.advance(1_000, &io);
    assert_eq!((a.steam_ml, a.fuel_used_mheat), (120, 80_000));
}

#[test]
fn boiler_feeds_engine_end_to_end() {
    let mut b = new_small_boiler();
    let io = plenty();
    b.advance(100_000, &io);
    let steam = b.advance(2_000, &io).steam_ml;
    let mut e = steam_engine();
    // 40 毫升汽 → 10 单位 = 10000 毫单位。
    assert_eq!(run_engine(&mut e, 2_000, 10, steam), (10_000, 40));
}
