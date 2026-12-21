//! 农业与生物 · 补给（later，下）分片验收（#619）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::json;
use std::path::Path;

const GROUP: &str = "bio-cls-supply-later-2";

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
    assert_eq!(plan.len(), 18);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

/// 档位与“提议”标记：(id, 档, 是否暂定)。
#[test]
fn tiers_and_provisional_flags_match_the_table() {
    let shard = load();
    for e in &shard.entries {
        assert_eq!(e.kind, "item", "{}", e.id);
        assert_eq!(e.fields["class"], "supply", "{}", e.id);
        let (tier, prov) = match e.id.as_str() {
            "base:fertilizer_rich" | "base:feed_mix" => (1, true),
            "base:royal_jelly" => (2, false),
            _ => (0, false),
        };
        assert_eq!(e.tier, Some(tier), "{}", e.id);
        assert_eq!(e.provisional, prov, "{}", e.id);
    }
}

/// 食材的类别与饱足值：(id, 类别, 饱足值)。
#[test]
fn food_groups_and_satiety_match_the_table() {
    let table = [
        ("base:produce_shroom", "produce", 1),
        ("base:fish_raw", "meat_egg", 2),
        ("base:cream", "dairy", 2),
        ("base:butter", "dairy", 1),
        ("base:cheese", "dairy", 3),
    ];
    let shard = load();
    for (id, group, satiety) in table {
        let e = entry(&shard, id);
        assert_eq!(e.fields["group"], group, "{id}");
        assert_eq!(e.fields["satiety"], satiety, "{id}");
    }
}

#[test]
fn shroom_is_a_harvest_that_also_grows_wild() {
    let shard = load();
    let e = entry(&shard, "base:produce_shroom");
    assert_eq!(e.fields["source"], "harvest");
    assert_eq!(e.fields["also_wild_patch"], true);
}

#[test]
fn maple_sapling_oozes_sap_through_a_spout() {
    let shard = load();
    let e = entry(&shard, "base:sapling_maple");
    assert_eq!(e.fields["role"], "sapling");
    assert_eq!(e.fields["climate_from"], "cool");
    assert_eq!(e.fields["climate_to"], "temperate");
    assert_eq!(e.fields["tap_attachment"], "spout");
    assert_eq!(e.fields["continuous_ooze"], true);
    assert_eq!(
        e.fields["temp_tol"],
        json!({"center": "temperate", "tol": 1})
    );
    assert_eq!(e.fields["main_output"], "maple_sap");
}

#[test]
fn giant_sapling_is_a_slow_high_volume_wood_tree_for_humid_regions() {
    let shard = load();
    let e = entry(&shard, "base:sapling_giant");
    assert_eq!(e.fields["role"], "sapling");
    assert_eq!(e.fields["climate_from"], "cold");
    assert_eq!(e.fields["climate_to"], "temperate");
    assert_eq!(e.fields["needs_humid"], true);
    assert_eq!(e.fields["volume_trait_base_high"], true);
    assert_eq!(e.fields["growth_slow"], true);
    assert_eq!(e.fields["temp_tol"], json!({"center": "cool", "tol": 1}));
    assert_eq!(e.fields["main_output"], "wood");
}

#[test]
fn maple_syrup_is_four_sap_for_one_portion() {
    let shard = load();
    let e = entry(&shard, "base:syrup_maple");
    assert_eq!(e.fields["from"], "maple_sap");
    assert_eq!(e.fields["sap_ratio"], 4);
    assert_eq!(e.fields["yield_portions"], 1);
    assert_eq!(e.fields["made_in"], json!(["cookware", "furnace"]));
    assert_eq!(e.fields["uses"], json!(["sweet_ingredient", "base:sugar"]));
}

#[test]
fn fertilizers_and_feeds_follow_the_table() {
    let shard = load();
    let rich = entry(&shard, "base:fertilizer_rich");
    assert_eq!(rich.fields["unit_quarter"], 1);
    assert_eq!(rich.fields["nutrient"], 50);
    assert_eq!(
        rich.fields["made_from"],
        json!(["fertilizer", "base:bone_meal"])
    );
    let bone = entry(&shard, "base:bone_meal");
    assert_eq!(
        bone.fields["sources"],
        json!(["culled_livestock", "sim_pod_bone_chip_ground"])
    );
    assert_eq!(bone.fields["upgrades"], "fertilizer");
    let feed = entry(&shard, "base:feed_mix");
    assert_eq!(feed.fields["from"], json!(["base:bran", "forage", "grain"]));
    assert_eq!(feed.fields["replaces_forage"], 2);
    assert_eq!(feed.fields["per"], 1);
    assert_eq!(feed.fields["livestock_cycle_cut_pct"], 10);
    let bran = entry(&shard, "base:bran");
    assert_eq!(bran.fields["byproduct_of"], "milling");
    assert_eq!(
        bran.fields["uses"],
        json!(["livestock_feed", "base:feed_mix"])
    );
}

#[test]
fn bee_products_carry_their_milli_quantities() {
    let shard = load();
    let jelly = entry(&shard, "base:royal_jelly");
    assert_eq!(jelly.fields["base_milli"], 100);
    assert_eq!(jelly.fields["byproduct_of"], "nectar_hive_centrifuge");
    assert_eq!(
        jelly.fields["uses"],
        json!(["apiary_lifespan_module", "domesticant"])
    );
    let pollen = entry(&shard, "base:pollen_cluster");
    assert_eq!(pollen.fields["hive_cycle_extra_milli"], 200);
    assert_eq!(pollen.fields["hand_pollinate_leaves"], true);
    assert_eq!(pollen.fields["same_effect_as"], "bee_pollination");
}

#[test]
fn livestock_by_products_and_dairy_chain_follow_the_table() {
    let shard = load();
    assert_eq!(
        entry(&shard, "base:hide").fields["source"],
        "culled_livestock"
    );
    assert_eq!(
        entry(&shard, "base:hide").fields["uses"],
        json!(["textile", "tanning"])
    );
    assert_eq!(
        entry(&shard, "base:feather").fields["source"],
        "culled_fowl"
    );
    let cream = entry(&shard, "base:cream");
    assert_eq!(cream.fields["from"], "fresh_milk");
    assert_eq!(cream.fields["made_in"], "base:cookware_churn");
    let butter = entry(&shard, "base:butter");
    assert_eq!(butter.fields["from"], "base:cream");
    assert_eq!(butter.fields["usable_as_ingredient"], true);
    let cheese = entry(&shard, "base:cheese");
    assert_eq!(cheese.fields["made_in"], "base:cookware_ferment_jar");
    assert_eq!(cheese.fields["method"], "curdle");
}

#[test]
fn yarn_and_cloth_are_spun_then_woven() {
    let shard = load();
    let yarn = entry(&shard, "base:yarn");
    assert_eq!(
        yarn.fields["from"],
        json!(["fluff", "base:produce_cotton", "fiber"])
    );
    assert_eq!(yarn.fields["made_by"], "base:spinner");
    let cloth = entry(&shard, "base:cloth");
    assert_eq!(cloth.fields["from"], "base:yarn");
    assert_eq!(cloth.fields["made_by"], "base:loom");
    assert_eq!(cloth.fields["uses"], json!(["filter", "bandage", "banner"]));
    assert_eq!(cloth.fields["consumer_class"], "material");
}
