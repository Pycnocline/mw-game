//! 大型汽轮机玩法验收：读分片，驱动 `power_large_turbines` 公开接口。
//! 期望值由登记册说明列手工推导：效率 = 峰值 × (2F − |流量 − F|) / 2F，
//! 每毫升汽在效率 e（千分）下换 e/2 毫单位，冷凝水为进汽的 9/10。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_thermal::power_large_turbines::*;
use mw_thermal::{efficiency_permille, TurbineIo, TurbineLimit};

const GROUP: &str = "power-large-turbines";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-large-turbines/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(id: &str, key: &str) -> u64 {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].to_string().parse().unwrap()
}

fn io(valve: u64, tank: u64, water_room: u64) -> TurbineIo {
    TurbineIo {
        valve_ml_s: valve,
        steam_in_tank_ml: tank,
        upstream_ml_s: 0,
        load_units_s: 1_000_000,
        port_cap: 1_000_000,
        water_room_ml: water_room,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let cov = coverage(&shard(), &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
}

#[test]
fn rotor_shard_values_match_presets_and_tiers() {
    for (id, best, peak, hours, tier) in [
        ("base:turbine_rotor_iron", 200, 70, 20, 2),
        ("base:turbine_rotor_steel", 400, 80, 40, 3),
        ("base:turbine_rotor_titanium", 800, 85, 80, 4),
        ("base:turbine_rotor_refractory", 1600, 90, 160, 5),
    ] {
        assert_eq!(num(id, "best_flow_ml_s"), best);
        assert_eq!(num(id, "peak_efficiency_pct"), peak);
        assert_eq!(num(id, "life_hours"), hours);
        let r = rotor_for(id).unwrap();
        assert_eq!(
            (r.best_ml_s, r.peak_permille, r.life_s),
            (best, peak * 10, hours * 3600)
        );
        assert_eq!(rotor_tier(id), Some(tier));
    }
    assert!(rotor_for("base:turbine_rotor_wood").is_none());
}

#[test]
fn iron_rotor_efficiency_peaks_at_best_flow() {
    let r = rotor_for("base:turbine_rotor_iron").unwrap();
    assert_eq!(efficiency_permille(r, 200, false), 700);
    // 偏离 100：700 × (400 − 100) / 400 = 525；流量 300 即 1.5F。
    assert_eq!(efficiency_permille(r, 300, false), 525);
    assert_eq!(efficiency_permille(r, 100, false), 525);
    assert_eq!(efficiency_permille(r, 200, true), 350);
}

#[test]
fn steam_valve_defaults_to_f_and_caps_at_one_and_half_f() {
    let steel = rotor_for("base:turbine_rotor_steel").unwrap();
    assert_eq!(valve_default_ml_s(steel), 400);
    assert_eq!(valve_max_ml_s(steel), 600);
    assert_eq!(clamp_valve_ml_s(steel, 0), 0);
    assert_eq!(clamp_valve_ml_s(steel, 500), 500);
    assert_eq!(clamp_valve_ml_s(steel, 9_999), 600);
    let valve = shard()
        .entries
        .into_iter()
        .find(|e| e.id == STEAM_VALVE_ID)
        .unwrap();
    assert_eq!(valve.fields["max_f_permille"], VALVE_MAX_PERMILLE);
    assert_eq!(valve.fields["default_f_permille"], VALVE_DEFAULT_PERMILLE);
}

#[test]
fn iron_turbine_at_default_valve_for_ten_seconds() {
    let mut t = turbine_with("base:turbine_rotor_iron").unwrap();
    let r = rotor_for("base:turbine_rotor_iron").unwrap();
    let out = t.advance(10_000, &io(valve_default_ml_s(r), 5_000, 10_000));
    // 200 毫升/秒 × 10 秒 = 2000 毫升汽；排水 1800；能量 2000 × 700/2 = 700000 毫单位。
    assert_eq!(out.steam_used_ml, 2_000);
    assert_eq!(out.water_out_ml, 1_800);
    assert_eq!(out.energy_mu, 700_000);
    assert_eq!(out.steam_left_ml, 3_000);
    assert_eq!(out.limit, TurbineLimit::None);
}

#[test]
fn valve_above_cap_behaves_like_one_and_half_f() {
    let r = rotor_for("base:turbine_rotor_iron").unwrap();
    let mut capped = turbine_with("base:turbine_rotor_iron").unwrap();
    let mut over = turbine_with("base:turbine_rotor_iron").unwrap();
    let a = capped.advance(2_000, &io(clamp_valve_ml_s(r, 300), 5_000, 10_000));
    let b = over.advance(2_000, &io(clamp_valve_ml_s(r, 9_999), 5_000, 10_000));
    assert_eq!(a, b);
    // 300 毫升/秒 × 2 秒 = 600 毫升汽，效率 525：600 × 525/2 = 157500。
    assert_eq!(a.steam_used_ml, 600);
    assert_eq!(a.energy_mu, 157_500);
}

#[test]
fn condensate_is_nine_tenths_and_full_tank_stops_intake() {
    assert_eq!(condensate_ml(10), 9);
    assert_eq!(condensate_ml(100), 90);
    assert_eq!(condensate_ml(15), 13);
    let mut t = turbine_with("base:turbine_rotor_iron").unwrap();
    // 水仓只剩 900 毫升：进汽 1000 毫升即满，之后不再进汽。
    let out = t.advance(60_000, &io(200, 100_000, 900));
    assert_eq!(out.steam_used_ml, 1_000);
    assert_eq!(out.water_out_ml, 900);
    assert_eq!(out.limit, TurbineLimit::CondensateFull);
}

#[test]
fn inlet_throttles_upstream_when_tank_is_full() {
    assert_eq!(inlet_accept_ml(500, 200), 200);
    assert_eq!(inlet_accept_ml(100, 200), 100);
    assert_eq!(inlet_accept_ml(0, 200), 0);
}

#[test]
fn rotor_wears_out_after_listed_life() {
    let mut t = turbine_with("base:turbine_rotor_iron").unwrap();
    // 寿命 20 小时 = 72_000 秒；每秒 200 毫升，共 14_400_000 毫升汽。
    let out = t.advance(72_000_000, &io(200, 20_000_000, 100_000_000));
    assert_eq!(out.steam_used_ml, 14_400_000);
    assert!(out.worn);
    assert!(t.worn());
}
