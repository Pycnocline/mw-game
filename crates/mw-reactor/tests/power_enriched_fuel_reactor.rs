//! 富集燃料堆玩法验收：读分片，驱动 `power_enriched_fuel_reactor` 公开接口。
//! 期望值按 Issue 说明列的数值手工推导（例如 1,620 × 100 ÷ 600 = 270 毫升），不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::enriched::Reactor;
use mw_reactor::power_enriched_fuel_reactor::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-enriched-fuel-reactor/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].as_u64().unwrap()
}

fn recipe(s: &Shard, id: &str, key: &str) -> String {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    let r = &e.fields["recipes"][0];
    match key {
        "energy_units" => r[key].as_u64().unwrap().to_string(),
        _ => r[key][0][0].as_str().unwrap().to_owned(),
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-enriched-fuel-reactor").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 12);
}

#[test]
fn shard_numbers_match_description() {
    let s = shard();
    let c = "base:enriched_reactor_controller_t4";
    assert_eq!((num(&s, c, "port_level"), num(&s, c, "port_count")), (4, 3));
    assert_eq!(num(&s, c, "output_cap"), 2_430);
    let cool = "base:reactor_coolant_port_t4";
    assert_eq!(num(&s, cool, "coolant_ml_per_100_units"), 1);
    let b = "base:reactor_booster_port_t4";
    assert_eq!(num(&s, b, "booster_ml_per_10_fuel_ml"), 1);
    assert_eq!(num(&s, b, "output_bonus_pct"), 50);
    for (n, v) in [(1, 600), (2, 1_800), (3, 5_400), (4, 16_200)] {
        let id = format!("base:enriched_fuel_t{n}");
        assert_eq!(num(&s, &id, "units_per_ml"), v);
        assert_eq!(recipe(&s, &id, "energy_units"), v.to_string());
        assert_eq!(recipe(&s, &id, "outputs"), "base:inert_waste_liquid");
    }
}

#[test]
fn fuel_table_follows_description_and_ids_are_in_shard() {
    let s = shard();
    let want = [600, 1_800, 5_400, 16_200];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(FUELS[i].units_per_ml, *w);
        assert_eq!(fuel(FUELS[i].id).unwrap().units_per_ml, *w);
        assert!(s.entries.iter().any(|e| e.id == FUELS[i].id));
    }
    assert!(fuel("base:enriched_fuel_t5").is_none());
    for id in [CONTROLLER_ID, CASING_ID, COOLANT_ID, BOOSTER_ID, WASTE_ID]
        .into_iter()
        .chain(PORT_IDS)
    {
        assert!(s.entries.iter().any(|e| e.id == id), "{id}");
    }
}

#[test]
fn controller_ports_sum_to_cap() {
    assert_eq!((PORT_COUNT, PORT_LEVEL, OUTPUT_CAP), (3, 4, 2_430));
    assert_eq!(OUTPUT_CAP % PORT_COUNT, 0);
}

#[test]
fn burn_scales_with_fuel_tier() {
    // 1,620 单位/秒 × 100 秒 = 162,000 单位。
    let u1 = usage(FUELS[0], false, 1_620, 100);
    assert_eq!(u1.energy_units, 162_000);
    assert_eq!(u1.fuel_ul, 270_000); // 162,000 / 600 = 270 毫升
    assert_eq!(u1.coolant_ul, 1_620_000); // 162,000 / 100 = 1,620 毫升
    assert_eq!((u1.booster_ul, u1.waste_ul), (0, 270_000));
    let u2 = usage(FUELS[1], false, 1_620, 100);
    assert_eq!(u2.fuel_ul, 90_000); // 162,000 / 1,800
    assert_eq!(u2.coolant_ul, 1_620_000);
    assert_eq!(usage(FUELS[3], false, 1_620, 100).fuel_ul, 10_000); // 162,000 / 16,200
}

#[test]
fn booster_burns_less_fuel_and_costs_a_tenth() {
    // 一号加增益：每毫升 600 × 1.5 = 900，162,000 / 900 = 180 毫升，增益液 18 毫升。
    let u = usage(FUELS[0], true, 1_620, 100);
    assert_eq!(u.fuel_ul, 180_000);
    assert_eq!(u.booster_ul, 18_000);
    assert_eq!(u.coolant_ul, 1_620_000);
    assert_eq!(u.waste_ul, 180_000);
    assert_eq!(value_per_ml(FUELS[0], true), 900);
    assert_eq!(value_per_ml(FUELS[2], true), 8_100);
}

#[test]
fn idle_and_cap() {
    assert_eq!(usage(FUELS[0], false, 0, 1_000), Usage::default());
    let u = usage(FUELS[0], false, 10_000, 1);
    assert_eq!(u.energy_units, 2_430);
    assert_eq!(u.fuel_ul, 4_050); // 2,430 / 600 = 4.05 毫升
    assert_eq!(u.coolant_ul, 24_300);
}

#[test]
fn coolant_shortage_limits_output() {
    assert_eq!(coolant_limited_output(10), 1_000);
    assert_eq!(coolant_limited_output(20), 2_000);
    assert_eq!(coolant_limited_output(100), 2_430);
    assert_eq!(coolant_limited_output(0), 0);
}

#[test]
fn full_waste_tank_limits_energy() {
    // 一号液，剩余 40 毫升废液空间：40 × 600 = 24,000 单位。
    assert_eq!(energy_until_waste_full(FUELS[0], false, 40_000), 24_000);
    assert_eq!(energy_until_waste_full(FUELS[0], false, 0), 0);
    let u = usage(FUELS[0], false, 2_430, 10);
    assert_eq!(u.waste_ul, 40_500);
    assert!(u.waste_ul > 40_000);
}

#[test]
fn matches_runtime_reactor_over_whole_run() {
    // 运行态与记账表对同一负载给出相同的燃料、冷却液、增益液消耗。
    for (tier, booster) in [(0, false), (1, false), (0, true)] {
        let want = usage(FUELS[tier], booster, 1_620, 100);
        let mut r = Reactor::new(tier, booster);
        let t = r.tanks_mut();
        t.fuel_ul = 1_000_000;
        t.coolant_ul = 2_000_000;
        t.booster_ul = 100_000;
        t.waste_room_ul = 1_000_000;
        let out = r.advance(100_000, 1_620, 20_000);
        assert_eq!(out.energy_mu, want.energy_units * 1_000);
        let t = r.tanks();
        assert_eq!(1_000_000 - t.fuel_ul, want.fuel_ul);
        assert_eq!(2_000_000 - t.coolant_ul, want.coolant_ul);
        assert_eq!(100_000 - t.booster_ul, want.booster_ul);
        assert_eq!(1_000_000 - t.waste_room_ul, want.waste_ul);
    }
}
