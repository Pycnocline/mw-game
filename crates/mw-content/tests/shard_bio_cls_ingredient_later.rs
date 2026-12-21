//! 农业与生物 · 配料（later）分片验收（#613）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::json;
use std::path::Path;

const GROUP: &str = "bio-cls-ingredient-later";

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
    assert_eq!(plan.len(), 12);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

/// 全部条目都是配料，种类与档位照登记册；只有“提议”的两项标暂定。
#[test]
fn every_entry_is_an_ingredient_with_table_tier() {
    let shard = load();
    for e in &shard.entries {
        assert_eq!(e.kind, "item", "{}", e.id);
        assert_eq!(e.fields["class"], "ingredient", "{}", e.id);
        assert_eq!(e.fields["role"], "ingredient", "{}", e.id);
        let tier = if e.id == "base:salt" { 1 } else { 0 };
        assert_eq!(e.tier, Some(tier), "{}", e.id);
        let prov = e.id == "base:salt" || e.id == "base:spice_chili";
        assert_eq!(e.provisional, prov, "{}", e.id);
    }
}

#[test]
fn coffee_ground_is_a_drink_ingredient_ground_from_beans() {
    let shard = load();
    let e = entry(&shard, "base:coffee_ground");
    assert_eq!(e.fields["category"], "drink");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["from"], "base:produce_coffee");
    assert_eq!(e.fields["made_in"], "base:cookware_quern");
    assert_eq!(e.fields["brew_main"], true);
}

#[test]
fn tea_dried_is_dried_on_the_rack_as_brew_main() {
    let shard = load();
    let e = entry(&shard, "base:tea_dried");
    assert_eq!(e.fields["category"], "drink");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["from"], "base:produce_tea");
    assert_eq!(e.fields["made_in"], "base:drying_rack");
    assert_eq!(e.fields["brew_main"], true);
}

#[test]
fn cocoa_powder_is_ground_and_feeds_cocoa_and_chocolate() {
    let shard = load();
    let e = entry(&shard, "base:cocoa_powder");
    assert_eq!(e.fields["category"], "dessert");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["from"], "base:produce_cocoa");
    assert_eq!(e.fields["made_in"], "base:cookware_quern");
    assert_eq!(e.fields["uses"], json!(["hot_cocoa", "base:chocolate"]));
}

#[test]
fn chocolate_is_one_sugar_plus_one_cocoa_without_nutrition_group() {
    let shard = load();
    let e = entry(&shard, "base:chocolate");
    assert_eq!(e.fields["satiety"], 1);
    assert_eq!(e.fields["counts_nutrition"], false);
    assert!(!e.fields.contains_key("group"));
    assert_eq!(
        e.fields["recipe_hint"],
        json!({"base:sugar": 1, "base:cocoa_powder": 1})
    );
}

#[test]
fn dried_grape_tofu_and_barley_flour_carry_their_nutrition_groups() {
    let shard = load();
    let table = [
        ("base:dried_grape", "produce", 1),
        ("base:tofu", "meat_egg", 2),
        ("base:flour_barley", "grain", 2),
    ];
    for (id, group, satiety) in table {
        let e = entry(&shard, id);
        assert_eq!(e.fields["group"], group, "{id}");
        assert_eq!(e.fields["satiety"], satiety, "{id}");
    }
    assert_eq!(
        entry(&shard, "base:dried_grape").fields["from"],
        "base:produce_grape"
    );
    assert_eq!(
        entry(&shard, "base:flour_barley").fields["from"],
        "base:produce_barley"
    );
    let tofu = entry(&shard, "base:tofu");
    assert_eq!(
        tofu.fields["recipe_hint"],
        json!({"soy_slurry": 2, "base:salt": 1})
    );
    assert_eq!(tofu.fields["vegetarian_meat_egg_source"], true);
}

#[test]
fn ice_shard_is_a_cooling_consumable_without_satiety_or_nutrition() {
    let shard = load();
    let e = entry(&shard, "base:ice_shard");
    assert_eq!(e.fields["category"], "cooling");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["counts_nutrition"], false);
    assert_eq!(e.fields["consumable_for"], "freeze");
    assert_eq!(
        e.fields["sources"],
        json!(["frost_crystal_hive_centrifuge", "cold_region_ice_ground"])
    );
}

#[test]
fn sugar_and_seasonings_do_not_count_toward_nutrition() {
    let shard = load();
    let sugar = entry(&shard, "base:sugar");
    assert_eq!(sugar.fields["satiety"], 1);
    assert_eq!(sugar.fields["seasoning"], true);
    assert_eq!(
        sugar.fields["from"],
        json!(["base:produce_beet", "base:syrup_maple"])
    );
    let salt = entry(&shard, "base:salt");
    assert_eq!(salt.fields["satiety"], 0);
    assert_eq!(salt.fields["counts_nutrition"], false);
    assert_eq!(salt.fields["from"], "brine_evaporation");
    let herb = entry(&shard, "base:spice_herb");
    assert_eq!(herb.fields["satiety"], 0);
    assert_eq!(herb.fields["from"], "base:produce_herb");
    assert_eq!(herb.fields["optional_for"], json!(["soup"]));
    let chili = entry(&shard, "base:spice_chili");
    assert_eq!(chili.fields["optional_for"], json!(["soup", "fry"]));
}
