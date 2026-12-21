//! 远行背囊玩法验收：读分片，驱动 `tools_expedition_pack_later` 公开接口。
//! 期望值取自说明列（24 格、2 罐各 8,000 毫升、软管一次 1,000 毫升）。

use mw_items::tools_expedition_pack_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-expedition-pack-later/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| {
                e.as_str()
                    .unwrap_or_else(|| e["id"].as_str().unwrap())
                    .to_owned()
            })
            .collect()
    };
    let want = ids(&plan["tools-expedition-pack-later"]);
    assert_eq!(ids(&shard()["entries"]), want);
    assert_eq!(want.len(), 6);
}

#[test]
fn pack_numbers_match_shard() {
    let f = &entry("base:pack_expedition")["fields"];
    assert_eq!(f["slots"], PACK_SLOTS);
    assert_eq!(f["tanks"], TANKS);
    assert_eq!(f["tank_capacity_ml"], TANK_CAPACITY_ML);
    assert_eq!(f["craft_grid"], serde_json::json!([CRAFT_GRID, CRAFT_GRID]));
    assert_eq!(f["placeable_as"], "locked_chest");
    assert_eq!((PACK_SLOTS, TANKS, TANK_CAPACITY_ML), (24, 2, 8_000));
    let c = entry("base:canister_copper");
    assert_eq!(c["fields"]["capacity_ml"], TANK_CAPACITY_ML);
    let keys: Vec<&str> = [Fluid::Water, Fluid::Fuel, Fluid::Coolant]
        .iter()
        .map(|f| f.key())
        .collect();
    assert_eq!(c["fields"]["fluids"], serde_json::json!(keys));
    assert_eq!(Fluid::from_key("base:lava"), None);
    assert_eq!(Fluid::from_key("base:coolant"), Some(Fluid::Coolant));
    let h = entry("base:pack_hose");
    assert_eq!(h["fields"]["step_ml"], HOSE_STEP_ML);
    assert_eq!(h["provisional"], true);
}

#[test]
fn tank_holds_8000_of_one_fluid() {
    let mut t = Tank::default();
    assert_eq!(t.fill(Fluid::Water, 9_000), 8_000);
    assert_eq!(t.amount(), 8_000);
    assert_eq!(t.fill(Fluid::Water, 1), 0, "已满");
    assert_eq!(t.fill(Fluid::Fuel, 1), 0, "不混装");
    assert_eq!(t.take(8_001), None);
    assert_eq!(t.take(8_000), Some(Fluid::Water));
    assert_eq!(t.fluid(), None, "取空后可换液体");
    assert_eq!(t.fill(Fluid::Fuel, 500), 500);
}

#[test]
fn hose_modes_cycle_with_wheel() {
    let mut p = ExpeditionPack::new();
    assert_eq!(p.mode(), HoseMode::Suck);
    p.scroll_mode(true);
    assert_eq!(p.mode(), HoseMode::Pour);
    p.scroll_mode(true);
    p.scroll_mode(true);
    assert_eq!(p.mode(), HoseMode::Suck);
    p.scroll_mode(false);
    assert_eq!(p.mode(), HoseMode::Drink);
}

#[test]
fn suck_pour_drink_move_1000_ml() {
    let mut p = ExpeditionPack::new();
    assert!(p.select_tank(1));
    assert!(!p.select_tank(2));
    for _ in 0..8 {
        assert_eq!(p.use_hose(Some(Fluid::Water)), HoseOutcome::Moved(1_000));
    }
    assert_eq!(p.use_hose(Some(Fluid::Water)), HoseOutcome::TankFull);
    assert_eq!(p.use_hose(Some(Fluid::Fuel)), HoseOutcome::FluidMismatch);
    assert_eq!(p.use_hose(None), HoseOutcome::FluidMismatch);
    assert_eq!(p.tank(1).unwrap().amount(), 8_000);
    assert_eq!(p.tank(0).unwrap().amount(), 0, "只动选中的罐");
    p.scroll_mode(false); // 吸取 -> 饮用
    assert_eq!(p.use_hose(None), HoseOutcome::Moved(1_000));
    p.scroll_mode(false); // 饮用 -> 倾倒
    assert_eq!(p.use_hose(None), HoseOutcome::Moved(1_000));
    assert_eq!(p.tank(1).unwrap().amount(), 6_000);
}

#[test]
fn drink_only_water_and_empty_fails() {
    let mut p = ExpeditionPack::new();
    p.scroll_mode(false);
    assert_eq!(p.use_hose(None), HoseOutcome::TankEmpty);
    p.scroll_mode(true); // 回到吸取
    p.use_hose(Some(Fluid::Coolant));
    p.scroll_mode(false);
    assert_eq!(p.use_hose(None), HoseOutcome::NotDrinkable);
    assert_eq!(p.tank(0).unwrap().amount(), 1_000);
    p.scroll_mode(false); // 倾倒
    assert_eq!(p.use_hose(None), HoseOutcome::Moved(1_000));
    assert_eq!(p.use_hose(None), HoseOutcome::TankEmpty);
}

#[test]
fn gauge_reports_tanks_and_mode() {
    let mut p = ExpeditionPack::new();
    p.use_hose(Some(Fluid::Fuel));
    p.select_tank(1);
    p.scroll_mode(true);
    let g = p.gauge();
    assert_eq!(g.tanks, [Some((Fluid::Fuel, 1_000)), None]);
    assert_eq!((g.mode, g.selected), (HoseMode::Pour, 1));
}

#[test]
fn blowtorch_draws_from_fuel_tank() {
    let mut p = ExpeditionPack::new();
    p.use_hose(Some(Fluid::Water));
    assert_eq!(p.draw_fuel(100), None, "水罐不能当燃料");
    p.select_tank(1);
    p.use_hose(Some(Fluid::Fuel));
    assert_eq!(p.draw_fuel(400), Some(1));
    assert_eq!(p.tank(1).unwrap().amount(), 600);
    assert_eq!(p.draw_fuel(700), None, "不足不动");
    assert_eq!(p.tank(1).unwrap().amount(), 600);
}
