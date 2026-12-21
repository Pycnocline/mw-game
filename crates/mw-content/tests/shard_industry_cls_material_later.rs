//! 工业核心 · 材料（later）分片验收（#649）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use std::path::Path;

const GROUP: &str = "industry-cls-material-later";

fn load() -> Shard {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/shards")
        .join(GROUP)
        .join("shard.json");
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(shard: &'a Shard, id: &str) -> &'a ShardEntry {
    shard.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = load();
    assert_eq!(shard.group, GROUP);
    let plan = shard_plan(GROUP).unwrap();
    assert_eq!(plan.len(), 6);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

/// 说明列的“加工档、硬度、导电”逐条核对：(id, 档, 硬度, 导电)。
#[test]
fn tier_hardness_and_conduction_match_the_table() {
    let table = [
        ("material:solder", 0, 1, true),
        ("material:electrum", 2, 2, true),
        ("material:nichrome", 3, 6, true),
        ("material:platinum", 4, 3, true),
        ("material:glass", 1, 3, false),
        ("material:clay", 0, 1, false),
    ];
    let shard = load();
    for (id, tier, hardness, conductive) in table {
        let e = entry(&shard, id);
        assert_eq!(e.kind, "material", "{id}");
        assert_eq!(e.tier, Some(tier), "{id}");
        assert_eq!(e.fields["hardness"], hardness, "{id}");
        assert_eq!(e.fields["conductive"], conductive, "{id}");
        assert!(!e.provisional, "{id}");
    }
}

#[test]
fn solder_is_a_tin_lead_alloy_for_joints() {
    let shard = load();
    let e = entry(&shard, "material:solder");
    assert_eq!(e.fields["class"], "alloy");
    assert_eq!(e.fields["alloy"], true);
    assert_eq!(
        e.fields["parts"],
        serde_json::json!(["material:tin", "material:lead"])
    );
    assert!(e.fields["ratio"].is_null());
    assert_eq!(
        e.fields["uses"],
        serde_json::json!(["component_joint", "control_board_joint"])
    );
}

#[test]
fn electrum_is_a_gold_silver_alloy_from_the_alloyer() {
    let shard = load();
    let e = entry(&shard, "material:electrum");
    assert_eq!(e.fields["alloy"], true);
    assert_eq!(
        e.fields["parts"],
        serde_json::json!(["material:gold", "material:silver"])
    );
    assert_eq!(e.fields["made_in"], "base:alloyer_t1");
    assert_eq!(
        e.fields["uses"],
        serde_json::json!(["cable_joint", "high_tier_port"])
    );
}

#[test]
fn nichrome_heats_the_second_lining() {
    let shard = load();
    let e = entry(&shard, "material:nichrome");
    assert_eq!(
        e.fields["parts"],
        serde_json::json!(["material:nickel", "material:chromium"])
    );
    assert_eq!(e.fields["made_in"], "base:alloyer_t1");
    assert_eq!(e.fields["lining_tier"], 2);
}

#[test]
fn platinum_has_no_ore_block_and_comes_from_tailings() {
    let shard = load();
    let e = entry(&shard, "material:platinum");
    assert_eq!(e.fields["class"], "metal");
    assert_eq!(e.fields["alloy"], false);
    assert_eq!(e.fields["source"], "tailings_trace");
    assert_eq!(e.fields["ore_block"], false);
}

#[test]
fn glass_has_five_forms_and_is_melted_from_quartz() {
    let shard = load();
    let e = entry(&shard, "material:glass");
    assert_eq!(e.fields["class"], "crystal");
    assert_eq!(e.fields["forms"], 5);
    assert_eq!(e.fields["made_from"], "material:quartz");
    // The block id stays separate from the material.
    assert_eq!(e.fields["block_not_conflicting"], "base:glass");
    assert_ne!(e.id, "base:glass");
}

#[test]
fn clay_cannot_melt_and_only_fires() {
    let shard = load();
    let e = entry(&shard, "material:clay");
    assert_eq!(e.fields["class"], "mineral");
    assert_eq!(e.fields["meltable"], false);
    assert_eq!(e.fields["fires_into"], "refractory_brick");
    assert_eq!(e.fields["forms"], serde_json::json!(["powder", "fines"]));
}
