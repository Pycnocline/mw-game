//! 农业与生物 · 补给（later，上）分片验收（#618）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::json;
use std::path::Path;

const GROUP: &str = "bio-cls-supply-later-1";

/// 说明列写“提议”的条目。
const PROVISIONAL: [&str; 7] = [
    "base:vinegar",
    "base:peat",
    "base:ash_plant",
    "base:sawdust",
    "base:wood_pulp",
    "base:paper",
    "base:lunch_box",
];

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
    assert_eq!(plan.len(), 30);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

#[test]
fn tiers_and_provisional_flags_match_the_table() {
    let shard = load();
    for e in &shard.entries {
        assert_eq!(e.kind, "item", "{}", e.id);
        assert_eq!(e.fields["class"], "supply", "{}", e.id);
        let tier = if e.id == "base:vinegar" { 3 } else { 0 };
        assert_eq!(e.tier, Some(tier), "{}", e.id);
        assert_eq!(
            e.provisional,
            PROVISIONAL.contains(&e.id.as_str()),
            "{}",
            e.id
        );
    }
}

/// 收获物的饱足值与类别：(id, 类别, 饱足值)。
#[test]
fn edible_produce_satiety_matches_the_table() {
    let table = [
        ("base:produce_grape", "produce", 1),
        ("base:produce_bamboo", "produce", 1),
        ("base:produce_cactus", "produce", 1),
        ("base:produce_peanut", "produce", 2),
        ("base:produce_cucumber", "produce", 1),
        ("base:nut", "produce", 2),
        ("base:citrus", "produce", 1),
        ("base:produce_leek", "produce", 1),
        ("base:produce_beet", "produce", 1),
        ("base:produce_barley", "grain", 2),
    ];
    let shard = load();
    for (id, group, satiety) in table {
        let e = entry(&shard, id);
        assert_eq!(e.fields["group"], group, "{id}");
        assert_eq!(e.fields["satiety"], satiety, "{id}");
    }
}

#[test]
fn raw_materials_are_not_edible() {
    let shard = load();
    for id in [
        "base:produce_coffee",
        "base:produce_tea",
        "base:produce_cane",
        "base:produce_flax",
        "base:produce_glowcap",
        "base:produce_cocoa",
        "base:produce_cotton",
        "base:produce_sunseed",
    ] {
        let e = entry(&shard, id);
        assert_eq!(e.fields["edible"], false, "{id}");
        assert!(!e.fields.contains_key("satiety"), "{id}");
    }
    assert_eq!(
        entry(&shard, "base:produce_coffee").fields["next"],
        "base:coffee_ground"
    );
    assert_eq!(
        entry(&shard, "base:produce_tea").fields["next"],
        "base:tea_dried"
    );
    assert_eq!(
        entry(&shard, "base:produce_cocoa").fields["next"],
        "base:cocoa_powder"
    );
}

#[test]
fn hops_are_ingredient_only_and_brew_with_barley() {
    let shard = load();
    let e = entry(&shard, "base:produce_hops");
    assert_eq!(e.fields["category"], "brewing");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["ingredient_only"], true);
    assert_eq!(e.fields["brews_with"], "base:produce_barley");
    assert_eq!(e.fields["brews_into"], "hop_barley_ale");
    assert_eq!(e.fields["source"], "harvest");
}

#[test]
fn grape_makes_wine_or_dried_grape() {
    let shard = load();
    let e = entry(&shard, "base:produce_grape");
    assert_eq!(e.fields["uses"], json!(["wine", "base:dried_grape"]));
    assert_eq!(e.fields["source"], "harvest");
}

#[test]
fn flax_spins_into_one_and_a_half_times_yarn_and_seeds_press_oil() {
    let shard = load();
    let e = entry(&shard, "base:produce_flax");
    assert_eq!(e.fields["category"], "fiber");
    assert_eq!(e.fields["edible"], false);
    assert_eq!(e.fields["spun_by"], "base:spinner");
    assert_eq!(e.fields["yarn_per_fiber_milli"], 1500);
    assert_eq!(e.fields["seed_press"], "plant_oil");
    assert_eq!(e.fields["source"], "harvest");
}

#[test]
fn harvest_extras_follow_the_table() {
    let shard = load();
    assert_eq!(
        entry(&shard, "base:produce_bamboo").fields["extra_on_harvest"],
        "bamboo_pole"
    );
    assert_eq!(
        entry(&shard, "base:produce_cactus").fields["press_extra_water_eighth"],
        1
    );
    let glow = entry(&shard, "base:produce_glowcap");
    assert_eq!(glow.fields["placed_light_level"], 6);
    assert_eq!(glow.fields["ground_for"], "glow_paint");
    let cane = entry(&shard, "base:produce_cane");
    assert_eq!(cane.fields["juice_gives"], "sugar");
    assert_eq!(cane.fields["residue_to"], "base:wood_pulp");
    assert_eq!(
        entry(&shard, "base:produce_beet").fields["juice_gives"],
        "base:sugar"
    );
    assert_eq!(
        entry(&shard, "base:produce_barley").fields["mills_into"],
        "base:flour_barley"
    );
}

#[test]
fn saplings_carry_range_tolerance_and_output() {
    let shard = load();
    let nut = entry(&shard, "base:sapling_nut");
    assert_eq!(nut.fields["role"], "sapling");
    assert_eq!(nut.fields["climate_from"], "cool");
    assert_eq!(nut.fields["climate_to"], "warm");
    assert_eq!(
        nut.fields["temp_tol"],
        json!({"center": "temperate", "tol": 1})
    );
    assert_eq!(nut.fields["main_output"], "base:nut");
    let citrus = entry(&shard, "base:sapling_citrus");
    assert_eq!(citrus.fields["climate_from"], "warm");
    assert_eq!(citrus.fields["climate_to"], "hot");
    assert_eq!(
        citrus.fields["temp_tol"],
        json!({"center": "warm", "tol": 1})
    );
    assert_eq!(citrus.fields["main_output"], "base:citrus");
}

#[test]
fn peat_ash_sawdust_pulp_and_paper_form_a_provisional_chain() {
    let shard = load();
    let peat = entry(&shard, "base:peat");
    assert_eq!(
        peat.fields["made_from"],
        json!({"compost_extra_minutes": 12, "water": 1})
    );
    assert_eq!(peat.fields["cycle_cut_pct"], 20);
    assert_eq!(
        peat.fields["boosts"],
        json!(["shroom", "base:produce_glowcap"])
    );
    assert_eq!(peat.fields["fuel_value_owner"], "power");
    assert_eq!(
        entry(&shard, "base:ash_plant").fields["fertilizer_equiv_eighth"],
        1
    );
    let sawdust = entry(&shard, "base:sawdust");
    assert_eq!(sawdust.fields["byproduct_of"], "base:saw_bench");
    assert_eq!(sawdust.fields["pressed_into"], "base:wood_pulp");
    assert_eq!(
        entry(&shard, "base:wood_pulp").fields["pressed_into"],
        "base:paper"
    );
    let paper = entry(&shard, "base:paper");
    assert_eq!(paper.fields["from"], "base:wood_pulp");
    assert_eq!(paper.fields["consumer_owner"], "research");
}

#[test]
fn lunch_box_holds_nine_cooked_dishes() {
    let shard = load();
    let e = entry(&shard, "base:lunch_box");
    assert_eq!(e.fields["handheld"], true);
    assert_eq!(e.fields["slots"], 9);
    assert_eq!(e.fields["accepts"], "cooked_dishes_only");
    assert_eq!(e.fields["eat_order"], "slot_order_unseen_first");
}

#[test]
fn vinegar_keeps_satiety_and_only_changes_the_recipe_book_entry() {
    let shard = load();
    let e = entry(&shard, "base:vinegar");
    assert_eq!(e.fields["satiety"], 0);
    assert_eq!(e.fields["counts_nutrition"], false);
    assert_eq!(e.fields["from"], "ethanol");
    assert_eq!(e.fields["optional_for"], json!(["pickle"]));
    assert_eq!(e.fields["changes_satiety"], false);
    assert_eq!(e.fields["recipe_book_variant"], true);
}

#[test]
fn seasonings_are_ingredient_only_with_zero_satiety() {
    let shard = load();
    for id in ["base:produce_garlic", "base:produce_herb"] {
        let e = entry(&shard, id);
        assert_eq!(e.fields["satiety"], 0, "{id}");
        assert_eq!(e.fields["ingredient_only"], true, "{id}");
    }
    assert_eq!(
        entry(&shard, "base:produce_herb").fields["dried_gives"],
        "base:spice_herb"
    );
}
