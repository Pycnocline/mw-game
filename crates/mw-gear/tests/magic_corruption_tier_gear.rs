//! 蚀钢工具、蚀钢锭与游离谐玩法验收：读分片，驱动 `magic_corruption_tier_gear` 公开接口。
//! 期望值取自登记册说明列：连锁最多 9 格、每格多耗 1、稳定度 80、副产 2，手工推导。

use mw_gear::magic_corruption_tier_gear::*;
use mw_gear::{Shape, ToolParts, ToolState};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/magic-corruption-tier-gear/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let found = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    found.unwrap().clone()
}

fn tool() -> ToolState {
    ToolState::new(ToolParts {
        shape: Shape::Pickaxe,
        blade: "steel".into(),
        handle: "steel".into(),
        binding: "steel".into(),
    })
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["magic-corruption-tier-gear"]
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
    assert_eq!(want.len(), 8);
    let decl: BTreeSet<String> = DECAY_TOOLS.iter().map(|d| d.0.to_owned()).collect();
    assert!(decl.is_subset(&want));
    assert_eq!(decl.len(), 6);
    assert!(is_chain_tool("base:decay_steel_axe_t5"));
    assert!(!is_chain_tool("base:decay_steel_ingot"));
}

#[test]
fn data_matches_register_text() {
    for (id, _, tier) in DECAY_TOOLS {
        let e = entry(id);
        assert_eq!(e["tier"], tier);
        assert_eq!(e["fields"]["chain_limit"], 9);
        assert_eq!(e["fields"]["extra_wear_per_block"], 1);
    }
    let ingot = entry("base:decay_steel_ingot");
    assert_eq!(ingot["tier"], 3);
    assert_eq!(ingot["fields"]["stability"], 80);
    assert_eq!(ingot["fields"]["byproduct"]["base:essence_free"], 2);
    assert_eq!(
        entry("base:essence_free")["fields"]["affects_player"],
        false
    );
}

#[test]
fn chain_mines_up_to_nine_with_one_extra_wear_each() {
    let mut t = tool();
    let r = chain_mine(&mut t, 500, 20, 1);
    // 9 格，每格 1 + 1 = 2 点：18
    assert_eq!((r.mined, r.wear, r.broken), (9, 18, false));
    assert_eq!(t.wear, 18);
}

#[test]
fn chain_with_few_neighbours_takes_only_those() {
    let mut t = tool();
    let r = chain_mine(&mut t, 500, 3, 1);
    assert_eq!((r.mined, r.wear), (3, 6));
    let single = chain_mine(&mut t, 500, 1, 1);
    assert_eq!((single.mined, single.wear), (1, 2));
    assert_eq!(chain_mine(&mut t, 500, 0, 1).mined, 0);
}

#[test]
fn chain_stops_when_tool_breaks() {
    let mut t = tool();
    // 上限 5，每格耗 2：第 3 格后磨损 6 ≥ 5，损坏停手
    let r = chain_mine(&mut t, 5, 9, 1);
    assert_eq!(r.mined, 3);
    assert!(r.broken);
    assert_eq!(t.wear, 5, "磨损不超过上限");
    assert_eq!(r.wear, 5);
    assert_eq!(chain_mine(&mut t, 5, 9, 1).mined, 0, "损坏的工具不再采");
}

#[test]
fn chain_is_same_for_any_base_wear_rule() {
    let mut t = tool();
    let r = chain_mine(&mut t, 500, 9, 3);
    assert_eq!(r.wear, 9 * 4);
}

#[test]
fn ingot_needs_stability_eighty_and_yields_free_essence() {
    assert!(!can_infuse_ingot(79));
    assert!(can_infuse_ingot(80));
    assert_eq!(free_essence_for(1), 2);
    assert_eq!(free_essence_for(5), 10);
}
