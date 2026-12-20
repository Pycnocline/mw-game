//! 世界与采掘 · 特产采集物分片验收（#746）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use std::path::Path;

const GROUP: &str = "world-biome-catalog";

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
    assert_eq!(plan.len(), 9);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

#[test]
fn red_crystal_item_fields() {
    let shard = load();
    let e = entry(&shard, "base:item_red_crystal");
    assert_eq!(e.kind, "item");
    assert_eq!(e.tier, Some(0));
    assert!(!e.provisional);
    assert_eq!(e.fields["name"], "赤晶");
    assert_eq!(e.fields["class"], "resource");
    assert_eq!(e.fields["obtained_from"], "赤晶簇");
    assert_eq!(e.fields["obtain_method"], "开采");
    assert_eq!(e.fields["required_energy_level"], 2);
    assert_eq!(e.fields["desc"], "开采赤晶簇所得，能级 2 配方需要。");
}

#[test]
fn red_crystal_material_fields() {
    let shard = load();
    let e = entry(&shard, "base:mat_red_crystal");
    assert_eq!(e.kind, "item");
    assert_eq!(e.tier, Some(0));
    assert_eq!(e.fields["material_class"], "晶体");
    assert_eq!(e.fields["required_energy_level"], 2);
    assert_eq!(e.fields["desc"], "晶体类材料，能级 2 配方需要。");
}

#[test]
fn seeds_and_derived_materials() {
    let shard = load();
    for (id, target) in [
        ("base:item_seed_resin", "胶汁藤"),
        ("base:item_seed_frost", "霜苔"),
        ("base:item_seed_crystal", "晶核"),
    ] {
        let e = entry(&shard, id);
        assert_eq!(e.tier, Some(1), "{id}");
        assert_eq!(e.fields["transplant_for"], target, "{id}");
        assert_eq!(e.fields["supplement"], true, "{id}");
    }
    assert_eq!(
        entry(&shard, "base:mat_resin").fields["derived_from"],
        "base:item_resin"
    );
    assert_eq!(
        entry(&shard, "base:item_resin").fields["obtain_method"],
        "割取"
    );
    assert_eq!(
        entry(&shard, "base:item_frost_moss").fields["obtain_method"],
        "采集"
    );
    assert_eq!(entry(&shard, "base:mat_frost_core").tier, Some(0));
}

#[test]
fn no_numbers_were_invented() {
    let shard = load();
    assert!(shard.entries.iter().all(|e| !e.provisional));
    assert!(shard
        .entries
        .iter()
        .all(|e| !e.fields.contains_key("recipes")));
}
