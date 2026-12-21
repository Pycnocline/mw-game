//! 后期田野内容分片验收：用 `load_shard`、`coverage`、`shard_plan` 核对覆盖，并逐字段断言。
//! 期望值取自登记册说明列，手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::{json, Value};
use std::path::Path;

fn shard() -> Shard {
    let p =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards/bio-cls-field-later/shard.json");
    load_shard(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> ShardEntry {
    shard().entries.into_iter().find(|e| e.id == id).unwrap()
}

fn f(id: &str, key: &str) -> Value {
    entry(id).fields.get(key).cloned().unwrap_or(Value::Null)
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    assert_eq!(s.group, "bio-cls-field-later");
    let plan = shard_plan("bio-cls-field-later").unwrap();
    assert_eq!(plan.len(), 23);
    let c = coverage(&s, &plan);
    assert!(c.missing.is_empty() && c.extra.is_empty(), "{c:?}");
    assert!(s
        .entries
        .iter()
        .all(|e| e.kind == "block" && e.tier == Some(0)));
    assert!(s.entries.iter().all(|e| f(&e.id, "class") == "field"));
}

#[test]
fn wild_hives_give_one_princess_and_regrow_in_fifteen_minutes() {
    for (id, species, habitat) in [
        ("base:wild_hive_marsh", "marsh", "wet_lowland"),
        ("base:wild_hive_deep", "deep", "deep_cave"),
        ("base:wild_hive_frost", "frost", "cold_zone"),
    ] {
        assert_eq!(f(id, "role"), "wild_hive", "{id}");
        assert_eq!(f(id, "species"), species, "{id}");
        assert_eq!(f(id, "princess_species"), species, "{id}");
        assert_eq!(f(id, "princess"), json!(["base:bee_princess", 1]), "{id}");
        assert_eq!(f(id, "drones"), "some", "{id}");
        assert_eq!(f(id, "habitat"), habitat, "{id}");
        assert_eq!(f(id, "world_block"), true, "{id}");
        assert_eq!(f(id, "hive_persists"), true, "{id}");
        assert_eq!(f(id, "regen_ms"), 15 * 60 * 1000, "{id}");
        assert!(!entry(id).provisional, "{id}");
    }
}

#[test]
fn wild_plants_match_yield_and_regrowth() {
    // 登记、产物、数量、再生分钟数、可否挖回。
    let rows = [
        (
            "base:wild_cactus",
            "base:produce_cactus",
            2,
            10,
            Some("base:seed_cactus"),
        ),
        (
            "base:wild_cane_patch",
            "base:produce_cane",
            2,
            15,
            Some("base:seed_cane"),
        ),
        ("base:wild_bamboo_grove", "base:produce_bamboo", 2, 12, None),
        (
            "base:wild_grape_vine",
            "base:produce_grape",
            3,
            10,
            Some("base:seed_grape"),
        ),
        (
            "base:wild_mushroom_patch",
            "base:produce_shroom",
            2,
            12,
            Some("base:seed_shroom"),
        ),
        (
            "base:wild_herb_patch",
            "base:produce_herb",
            2,
            10,
            Some("base:seed_herb"),
        ),
    ];
    for (id, item, n, mins, seed) in rows {
        assert_eq!(f(id, "role"), "wild_plant", "{id}");
        assert_eq!(f(id, "yield"), json!([item, n]), "{id}");
        assert_eq!(f(id, "regen_ms"), mins * 60_000, "{id}");
        match seed {
            Some(s) => {
                assert_eq!(f(id, "dig_tool"), "base:tool_transplant_spade", "{id}");
                assert_eq!(f(id, "dig_result"), s, "{id}");
            }
            None => assert!(f(id, "dig_tool").is_null() && f(id, "dig_result").is_null()),
        }
    }
    assert_eq!(
        f("base:wild_cactus", "yield_fluid"),
        json!(["base:water", [1, 8]])
    );
    assert_eq!(
        (
            f("base:wild_cactus", "temp_from"),
            f("base:wild_cactus", "temp_to")
        ),
        (json!(3), json!(4))
    );
    assert_eq!(
        f("base:wild_bamboo_grove", "occasional_drop"),
        "bamboo_pole"
    );
    assert_eq!(f("base:wild_grape_vine", "climbing"), true);
}

#[test]
fn wild_trees_drop_and_climate_bands() {
    // 登记、掉落、温度带范围。
    let rows = [
        (
            "base:wild_nut_tree",
            json!(["base:nut", "base:sapling_nut"]),
            1,
            3,
        ),
        (
            "base:wild_citrus_tree",
            json!(["base:citrus", "base:sapling_citrus"]),
            3,
            4,
        ),
        ("base:wild_maple", json!(["base:sapling_maple"]), 1, 2),
        (
            "base:wild_giant_tree",
            json!(["base:sapling_giant", "base:log_giant"]),
            0,
            1,
        ),
    ];
    for (id, drops, from, to) in rows {
        assert_eq!(f(id, "role"), "wild_tree", "{id}");
        assert_eq!(f(id, "drops"), drops, "{id}");
        assert_eq!(
            (f(id, "temp_from"), f(id, "temp_to")),
            (json!(from), json!(to)),
            "{id}"
        );
    }
    assert_eq!(f("base:wild_maple", "tap"), "base:sap_tap");
    assert_eq!(f("base:wild_maple", "tap_yield"), "base:fluid_maple_sap");
    assert_eq!(f("base:wild_giant_tree", "rare"), true);
    assert_eq!(f("base:wild_nut_tree", "starter_source"), true);
}

#[test]
fn logs_and_leaves_per_tree() {
    for t in ["nut", "citrus", "maple", "giant"] {
        let log = format!("base:log_{t}");
        let leaves = format!("base:leaves_{t}");
        assert_eq!(f(&log, "tree"), t);
        assert_eq!(f(&log, "processing"), json!(["planks", "fuel"]), "{log}");
        assert_eq!(f(&leaves, "role"), "leaves");
        assert_eq!(f(&leaves, "sapling"), format!("base:sapling_{t}"));
        assert_eq!(f(&leaves, "pollinated_next_harvest_drop"), "mixed_sapling");
    }
    assert_eq!(f("base:log_nut", "hard"), true);
    assert!(f("base:log_citrus", "hard").is_null());
    // 巨杉出材约 3 倍：提议值，标暂定。
    assert_eq!(f("base:log_giant", "timber_percent_of_native"), 300);
    assert!(entry("base:log_giant").provisional);
    assert!(!entry("base:log_maple").provisional);
}

#[test]
fn replacement_soils_are_provisional_and_differ_from_farmland() {
    let humus = "base:soil_humus";
    assert!(entry(humus).provisional);
    assert_eq!(f(humus, "replaces"), "base:farmland");
    assert_eq!(f(humus, "nutrient_cap"), 150);
    assert_eq!(
        (f(humus, "water_radius_base"), f(humus, "water_radius")),
        (json!(4), json!(6))
    );
    let m = f(humus, "made_from");
    assert_eq!(m["machine"], "base:composter");
    assert_eq!(m["inputs"], json!([["base:biomass", 1], ["base:dirt", 4]]));
    let bog = "base:soil_bog";
    assert!(entry(bog).provisional);
    assert_eq!(f(bog, "nutrient_cap"), 100);
    assert_eq!(
        (f(bog, "humid_band_shift"), f(bog, "humid_band_max")),
        (json!(1), json!(2))
    );
    assert_eq!(f(bog, "made_from_items"), json!(["base:peat", "base:dirt"]));
    // 登记册未给产出数量与耗时，不写配方。
    assert!(f(humus, "recipes").is_null() && f(bog, "recipes").is_null());
}
