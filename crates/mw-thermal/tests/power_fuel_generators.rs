//! 燃料发电机玩法验收：读分片，驱动 `power_fuel_generators` 公开接口。
//! 期望值由登记册说明列手工推导：1 毫热在效率 e% 下换 e/100 毫单位。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_thermal::power_fuel_generators::*;
use mw_thermal::{heat_of, Burn, InsertError};

const GROUP: &str = "power-fuel-generators";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-fuel-generators/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn field(id: &str, key: &str) -> u64 {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].to_string().parse().unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let cov = coverage(&shard(), &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
}

#[test]
fn shard_numbers_match_catalog_text() {
    assert_eq!(field(GENERATOR_T2_ID, "max_out"), 90);
    assert_eq!(field(GENERATOR_T2_ID, "efficiency_pct"), 60);
    assert_eq!(field(GAS_GENERATOR_T1_ID, "max_out"), 30);
    assert_eq!(field(COMBUSTOR_CONTROLLER_ID, "max_out_per_port"), 270);
    assert_eq!(field(COMBUSTOR_CONTROLLER_ID, "efficiency_pct"), 80);
    for (id, heat) in [
        ("base:firewood", 300),
        ("base:coke", 1600),
        ("base:plant_oil", 200),
        ("base:refined_fuel", 1800),
        ("base:fuel_gas", 300),
        ("base:high_energy_fuel", 4000),
    ] {
        assert_eq!(field(id, "heat"), heat, "{id}");
        assert_eq!(heat_of(id).unwrap().heat, heat, "{id}");
    }
}

#[test]
fn liquid_generator_t2_caps_at_90_and_burns_at_60_percent() {
    let mut g = generator_for(GENERATOR_T2_ID).unwrap();
    g.insert(heat_of("refined_fuel").unwrap(), 100).unwrap();
    // 100 毫升精制燃料 1800 热，效率 60% 共 1080 单位；负载 200 被截到 90。
    let (out, burnt) = g.advance(1_000, 200);
    assert_eq!(out, 90_000);
    assert_eq!(burnt, 150_000);
    // 余下 1080 - 90 = 990 单位，按 90 单位/秒再烧 11 秒。
    assert_eq!(g.advance(11_000, 90).0, 990_000);
    assert_eq!(g.heat_milli(), 0);
    assert_eq!(g.advance(1_000, 90).0, 0);
}

#[test]
fn gas_generator_t1_caps_at_30_and_rejects_liquid() {
    let mut g = generator_for(GAS_GENERATOR_T1_ID).unwrap();
    assert_eq!(
        g.insert(heat_of("plant_oil").unwrap(), 100),
        Err(InsertError::WrongClass)
    );
    g.insert(heat_of("fuel_gas").unwrap(), 100).unwrap();
    // 300 热 × 60% = 180 单位；30 单位/秒共 6 秒。
    assert_eq!(g.advance(10_000, 100).0, 180_000);
    assert_eq!(g.heat_milli(), 0);
}

#[test]
fn liquid_generator_rejects_gas_and_solid() {
    let mut g = generator_for(GENERATOR_T2_ID).unwrap();
    for id in ["fuel_gas", "firewood", "coke"] {
        assert_eq!(
            g.insert(heat_of(id).unwrap(), 1),
            Err(InsertError::WrongClass),
            "{id}"
        );
    }
}

#[test]
fn combustor_ports_each_270_at_80_percent_for_liquid_and_gas() {
    let mut ports = combustor_ports(3);
    ports[0]
        .insert(heat_of("high_energy_fuel").unwrap(), 100)
        .unwrap();
    ports[1].insert(heat_of("fuel_gas").unwrap(), 100).unwrap();
    assert_eq!(
        ports[2].insert(heat_of("coke").unwrap(), 1),
        Err(InsertError::WrongClass)
    );
    // 每口每秒上限 270；高能燃料 4000 热 × 80% = 3200 单位，首秒后剩 2930；再 11 秒需求 2970，燃料耗尽只得 2930。
    assert_eq!(ports[0].advance(1_000, 1_000).0, 270_000);
    assert_eq!(ports[0].advance(11_000, 270).0, 2_930_000);
    assert_eq!(ports[0].heat_milli(), 0);
    // 可燃气 300 热 × 80% = 240 单位；270 单位/秒下不足 1 秒耗尽。
    assert_eq!(ports[1].advance(1_000, 270).0, 240_000);
    assert_eq!(ports[2].advance(1_000, 270).0, 0);
}

#[test]
fn spec_lookup_and_fuel_classes() {
    assert_eq!(spec_for("base:generator_t2").unwrap().max_out, 90);
    assert!(spec_for("base:generator").is_none());
    assert_eq!(burn_class("base:firewood"), Some(Burn::Solid));
    assert_eq!(burn_class("high_energy_fuel"), Some(Burn::Liquid));
    assert_eq!(burn_class("fuel_gas"), Some(Burn::Gas));
    assert_eq!(burn_class("stone"), None);
    let t2 = spec_for(GENERATOR_T2_ID).unwrap();
    assert!(accepts_fuel(&t2, "plant_oil"));
    assert!(!accepts_fuel(&t2, "fuel_gas"));
}

#[test]
fn energy_per_portion_uses_efficiency() {
    let t2 = spec_for(GENERATOR_T2_ID).unwrap();
    let combustor = spec_for(COMBUSTOR_CONTROLLER_ID).unwrap();
    let oil = heat_of("plant_oil").unwrap();
    // 200 热 = 200_000 毫热；60% 为 120_000，80% 为 160_000，两份加倍。
    assert_eq!(energy_mu_of(oil, &t2, 1), 120_000);
    assert_eq!(energy_mu_of(oil, &combustor, 2), 320_000);
    // 固体按 1 件：焦炭 1600 热 × 60% = 960 单位。
    assert_eq!(energy_mu_of(heat_of("coke").unwrap(), &t2, 1), 960_000);
}
