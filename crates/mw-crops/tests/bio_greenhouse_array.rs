//! 温室阵列玩法验收：读分片，驱动 `bio_greenhouse_array` 与既有 `Greenhouse`。
//! 期望值取自登记册说明列，手工推导。

mod common;
use common::*;
use mw_crops::bio_greenhouse_array::*;
use mw_crops::{GhBlock, GhEvent, GhStock, Greenhouse};
use mw_genome::Capacity;
use serde_json::Value;
use std::collections::BTreeSet;

fn shard_text() -> String {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/bio-greenhouse-array/shard.json"
    );
    std::fs::read_to_string(p).unwrap()
}

fn field(id: &str, key: &str) -> Value {
    let v: Value = serde_json::from_str(&shard_text()).unwrap();
    let e = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap()["fields"][key].clone()
}

#[test]
fn coverage_matches_plan() {
    let plan = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shard-plan.json"
    );
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let want: BTreeSet<String> = plan["bio-greenhouse-array"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let v: Value = serde_json::from_str(&shard_text()).unwrap();
    assert_eq!(v["group"], "bio-greenhouse-array");
    let have: BTreeSet<String> = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(have.len(), 9);
}

#[test]
fn controllers_have_listed_slots_power_and_shift() {
    assert_eq!(field("base:greenhouse_t3", "slots"), 8);
    assert_eq!(field("base:greenhouse_t4", "slots"), 32);
    assert_eq!(field("base:greenhouse_t3", "base_power_per_s"), 32);
    assert_eq!(field("base:greenhouse_t4", "max_shift"), 2);
    assert_eq!(slot_count(3), Some(8));
    assert_eq!(slot_count(4), Some(32));
    assert_eq!(slot_count(5), None);
    assert_eq!(shell_tier(4), Some(4));
    assert_eq!(max_shift(4), Some(2));
    assert_eq!(module_max_shift(3), Some(1));
    // 驱动既有控制器：槽数与平移上限
    let mut g3 = Greenhouse::new(3);
    let mut g4 = Greenhouse::new(4);
    assert!(g3.set_slot(7, 0, SEED, 1, 0).is_ok() && g3.set_slot(8, 0, SEED, 1, 0).is_err());
    assert!(g4.set_slot(31, 0, SEED, 1, 0).is_ok() && g4.set_slot(32, 0, SEED, 1, 0).is_err());
    assert!(g3.set_shift(1, 0).is_ok() && g3.set_shift(2, 0).is_err());
    assert!(g4.set_shift(2, -2).is_ok() && g4.set_shift(3, 0).is_err());
}

#[test]
fn power_is_base_plus_slots_plus_shift() {
    // 空载 32；两个有作物的槽 +4；温度平移 1 档、湿度平移 -1 档 +16
    assert_eq!(power_w(0, 0), 32);
    assert_eq!(power_w(2, 0), 36);
    assert_eq!(power_w(2, 2), 52);
    let mut g = Greenhouse::new(4);
    g.set_slot(0, 0, SEED, 64, 0).unwrap();
    g.set_slot(1, 0, SEED, 1, 0).unwrap();
    g.set_shift(1, -1).unwrap();
    assert_eq!(g.power_w(), power_w(2, 2));
    assert_eq!(
        field("base:greenhouse_climate_module_t4", "power_per_step_per_s"),
        8
    );
}

#[test]
fn slot_holds_one_trait_set_and_64_plants() {
    let other = mw_crops::Traits { growth: 1, ..SEED };
    assert_eq!(merge_plants((SEED, 40), (SEED, 24)), Ok((SEED, 64)));
    assert!(merge_plants((SEED, 40), (SEED, 25)).is_err());
    assert!(merge_plants((SEED, 1), (other, 1)).is_err());
    assert_eq!(field("base:greenhouse_slot", "max_plants"), 64);
    let mut g = Greenhouse::new(3);
    assert!(g.set_slot(0, 0, SEED, 64, 0).is_ok());
    assert!(g.set_slot(1, 0, SEED, 65, 0).is_err());
}

#[test]
fn water_is_ten_micro_per_plant_stage() {
    assert_eq!(stage_water_micro(64), 640);
    assert_eq!(
        field("base:greenhouse_port_fluid", "water_micro_per_plant_stage"),
        10
    );
    // 一株需 10：库存 10 时开局扣完；库存 9 时缺 1，停摆
    let run = |water_micro| {
        let mut g = Greenhouse::new(3);
        g.set_slot(0, 0, SEED, 1, 0).unwrap();
        let mut stock = GhStock {
            fertilizer: 1,
            water_micro,
            ..Default::default()
        };
        let ev = g.advance_to(1, TEMPERATE, &mut stock, &table(), 100, &Capacity(1000));
        (stock.water_micro, ev)
    };
    assert_eq!(run(10), (0, vec![]));
    let (left, ev) = run(9);
    assert_eq!(left, 9);
    assert!(matches!(
        ev[..],
        [GhEvent::Blocked {
            why: GhBlock::Water { missing: 1 },
            ..
        }]
    ));
}

#[test]
fn ports_follow_their_purpose() {
    assert!(port_allows(PortKind::Item, Flow::In) && port_allows(PortKind::Item, Flow::Out));
    assert!(port_allows(PortKind::Fluid, Flow::In) && !port_allows(PortKind::Fluid, Flow::Out));
    assert!(port_allows(PortKind::Power, Flow::In) && !port_allows(PortKind::Power, Flow::Out));
}
