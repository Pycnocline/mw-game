//! Group `industry-misc-later`: shard coverage and the data fields of the table
//! (decor, materials, resources, fluids). Mechanism tests live in `misc_later/`.
//! Expected values come from the issue's table, not from the modules.

mod misc_later;

use misc_later::{entry, read, GROUP};
use std::collections::BTreeSet;

#[test]
fn shard_ids_equal_plan() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    assert_eq!(want.len(), 46);
}

#[test]
fn materials_match_the_table() {
    // (id, tier, hardness, conductive)
    let table = [
        ("material:uranium", 3, 5, false),
        ("material:brass", 1, 3, true),
        ("material:resin", 0, 1, false),
    ];
    for (id, tier, hard, cond) in table {
        let e = entry(id);
        assert_eq!(e["kind"], "material", "{id}");
        assert_eq!(e["tier"], tier, "{id}");
        assert_eq!(e["fields"]["hardness"], hard, "{id}");
        assert_eq!(e["fields"]["conductive"], cond, "{id}");
    }
    assert_eq!(entry("material:brass")["fields"]["alloy"], true);
    assert_eq!(entry("material:resin")["fields"]["class"], "polymer");
    assert_eq!(entry("material:resin")["fields"]["source"], "resin_vine");
}

#[test]
fn decor_blocks_are_pure_decor() {
    for id in [
        "base:industrial_lamp",
        "base:catwalk",
        "base:stripe_floor",
        "base:tier_plaque",
        "base:floor_grate",
    ] {
        let e = entry(id);
        assert_eq!(e["kind"], "block", "{id}");
        assert_eq!(e["fields"]["class"], "decor", "{id}");
        assert_eq!(e["fields"]["decor_only"], true, "{id}");
    }
    assert_eq!(
        entry("base:industrial_lamp")["fields"]["signal_line"],
        false
    );
    assert_eq!(entry("base:catwalk")["fields"]["walkable"], true);
    assert_eq!(entry("base:floor_grate")["fields"]["walkable"], true);
    assert_eq!(
        entry("base:floor_grate")["fields"]["affects_cleanliness"],
        false
    );
}

#[test]
fn new_ore_blocks_have_no_distribution_yet() {
    let clay = entry("base:ore_clay");
    assert_eq!(clay["fields"]["depth"], "surface_shallow");
    assert_eq!(clay["fields"]["outcrop"], false);
    assert_eq!(clay["fields"]["root"], false);
    assert_eq!(clay["fields"]["needs_world_registration"], true);
    let u = entry("base:ore_uranium");
    assert_eq!(u["fields"]["new"], true);
    assert_eq!(u["fields"]["raw_for"], "source_rod");
    assert!(u["fields"]["distribution"].is_null());
}

#[test]
fn fluids_and_shield_plate_data() {
    let o = entry("base:oxygen");
    assert_eq!(o["fields"]["ventable"], true);
    assert_eq!(o["fields"]["vent_is_own_loss_line"], true);
    assert_eq!(
        entry("base:acid")["fields"]["uses"],
        serde_json::json!(["metal_refining", "chip_etching"])
    );
    let p = entry("base:source_shield_plate");
    assert_eq!(
        p["fields"]["made_from"],
        serde_json::json!(["lead_plate", "stainless_plate"])
    );
    assert_eq!(p["fields"]["missing_cell"], "not_formed");
    assert_eq!(p["fields"]["radiation_damage"], false);
    let sc = entry("base:scrubber");
    assert_eq!(sc["kind"], "item");
    assert_eq!(sc["fields"]["into"], "base:powder_carbon");
}
