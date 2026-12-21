//! 生质装备组玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_gear::magic_life_essence_gear::*;
use mw_gear::{Shape, ToolParts, ToolState};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-life-essence-gear";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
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

fn tool() -> ToolState {
    ToolState::new(ToolParts {
        shape: Shape::Pickaxe,
        blade: "steel".into(),
        handle: "wood".into(),
        binding: "steel".into(),
    })
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 30);
    let mut built = BTreeSet::new();
    for p in PIECES {
        for t in ARMOR_TIERS {
            built.insert(armor_id(p, t).unwrap());
        }
    }
    for k in TOOLS {
        for t in TOOL_TIERS {
            built.insert(infused_id(k, t).unwrap());
        }
    }
    assert_eq!(built.len(), 28);
    assert!(built.is_subset(&want));
}

#[test]
fn armor_has_two_module_slots_and_no_negative_status() {
    assert_eq!(
        armor_id("helmet", 1).as_deref(),
        Some("base:harmony_helmet_t1")
    );
    assert_eq!(
        armor_id("boots", 5).as_deref(),
        Some("base:harmony_boots_t5")
    );
    assert_eq!(armor_id("boots", 6), None);
    assert_eq!(armor_id("cape", 1), None);
    for p in PIECES {
        for t in ARMOR_TIERS {
            let e = entry(&armor_id(p, t).unwrap());
            assert_eq!(e["tier"], t);
            assert_eq!(e["fields"]["module_slots"], 2);
            assert_eq!(e["fields"]["negative_status"], false);
            assert_eq!(e["provisional"], false);
        }
    }
    let mut m = Modules::new();
    m.install("a").unwrap();
    m.install("b").unwrap();
    assert_eq!(m.install("c"), Err(GearError::SlotsFull));
    assert_eq!(m.installed(), ["a", "b"]);
}

#[test]
fn infused_tool_repairs_one_point_per_use_for_five_ml() {
    for k in TOOLS {
        for t in TOOL_TIERS {
            let e = entry(&infused_id(k, t).unwrap());
            assert_eq!(e["fields"]["durability"], 1000);
            assert_eq!(e["fields"]["auto_repair_ml_per_point"], 5);
        }
    }
    assert_eq!(infused_id("pickaxe", 1), None);
    let mut t = tool();
    let mut acct = 12;
    // 磨损 10 后修复 1：磨损 9、账户 7；再用一次：磨损 18 再 -1 = 17、账户 2；账户不足 5 不再修。
    assert!(!use_infused(&mut t, 10, &mut acct));
    assert_eq!((t.wear, acct), (9, 7));
    assert!(!use_infused(&mut t, 10, &mut acct));
    assert_eq!((t.wear, acct), (18, 2));
    assert!(!use_infused(&mut t, 10, &mut acct));
    assert_eq!((t.wear, acct), (28, 2));
}

#[test]
fn infused_tool_without_wear_costs_nothing_and_broken_stays_broken() {
    let mut t = tool();
    let mut acct = 100;
    assert!(!use_infused(&mut t, 0, &mut acct));
    assert_eq!((t.wear, acct), (0, 100));
    // 一次磨损到上限：损坏（待修），不自动修，不扣账户。
    assert!(use_infused(&mut t, 2_000, &mut acct));
    assert_eq!((t.wear, acct), (1000, 100));
    assert!(use_infused(&mut t, 1, &mut acct));
    assert_eq!((t.wear, acct), (1000, 100));
    assert!(t.is_broken(INFUSED_DURABILITY));
}

#[test]
fn ingot_takes_five_hundred_ml() {
    assert_eq!(
        entry("base:infused_steel_ingot")["fields"]["infuse_ml"],
        500
    );
    assert_eq!(ingot_cost_ml(3), 1500);
    let mut acct = 1_200;
    infuse_ingots(&mut acct, 2).unwrap();
    assert_eq!(acct, 200);
    assert_eq!(infuse_ingots(&mut acct, 1), Err(GearError::Short(300)));
    assert_eq!(acct, 200);
    assert_eq!(entry("base:repair_paste_infused")["tier"], 2);
}
