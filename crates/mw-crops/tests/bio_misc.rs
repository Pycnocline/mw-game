//! 农业与饮食零散规则玩法验收：读分片，驱动 `bio_misc`。期望值取自登记册说明列，手工推导。

use mw_crops::bio_misc::*;
use mw_crops::stage_ms;
use mw_genome::Climate;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-misc/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let v = shard();
    let e = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap().clone()
}

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let v = shard();
    assert_eq!(v["group"], "bio-misc");
    let have: BTreeSet<String> = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, ids(&plan["bio-misc"]));
    assert_eq!(have.len(), 19);
    assert_eq!(entry("base:tool_genome_scanner")["provisional"], true);
    assert_eq!(entry("base:climate_probe")["provisional"], false);
}

fn meals(n: usize, kinds: usize) -> Vec<String> {
    (0..n).map(|i| format!("dish{}", i % kinds)).collect()
}

fn tier_of(list: &[String]) -> u8 {
    let refs: Vec<&str> = list.iter().map(String::as_str).collect();
    variety_tier(distinct_dishes(&refs))
}

#[test]
fn variety_tiers_follow_distinct_dishes_in_last_twelve() {
    // 12 次进食中不同菜品 3、4、6、7、9、10、12 种
    for (kinds, tier) in [(3, 0), (4, 1), (6, 1), (7, 2), (9, 2), (10, 3), (12, 3)] {
        assert_eq!(tier_of(&meals(12, kinds)), tier, "{kinds} 种");
    }
    // 只看最近 12 次：前面 6 次各不相同，之后 12 次只吃 2 种，档位为 0
    let mut long: Vec<String> = (0..6).map(|i| format!("old{i}")).collect();
    long.extend(meals(12, 2));
    assert_eq!(tier_of(&long), 0);
    assert_eq!(distinct_dishes(&[]), 0);
    let f = |t| variety_effects(t);
    assert_eq!((f(1).regen_pct, f(1).craft_mine_pct), (10, 0));
    assert_eq!((f(2).regen_pct, f(2).craft_mine_pct), (10, 5));
    assert_eq!((f(3).regen_pct, f(3).craft_mine_pct), (20, 10));
    assert_eq!(f(0), Default::default());
    assert_eq!(entry("base:buff_variety_t3")["fields"]["regen_pct"], 20);
    assert_eq!(entry("base:buff_variety_t2")["fields"]["craft_mine_pct"], 5);
}

#[test]
fn nutrient_buffs_trigger_at_fifty() {
    assert_eq!(nutrient_effects([49, 49, 49, 49]), Default::default());
    assert_eq!(nutrient_effects([50, 0, 0, 0]).move_pct, 5);
    assert_eq!(nutrient_effects([0, 50, 0, 0]).regen_pct, 10);
    assert_eq!(nutrient_effects([0, 0, 50, 0]).melee_pct, 10);
    assert_eq!(nutrient_effects([0, 0, 0, 50]).fall_pct, -20);
    assert_eq!(nutrient_effects([50, 50, 50, 49]).craft_speed_pct, 0);
    let all = nutrient_effects([50, 60, 70, 80]);
    assert_eq!(
        (all.move_pct, all.regen_pct, all.melee_pct, all.fall_pct),
        (5, 10, 10, -20)
    );
    assert_eq!(all.craft_speed_pct, 5);
    assert_eq!(entry("base:buff_nutrient_dairy")["fields"]["fall_pct"], -20);
}

#[test]
fn presets_decay_satiety_by_game_time() {
    use DietPreset::*;
    assert_eq!(satiety_after(Relaxed, 10, 1_000_000), None);
    // 标准：每 4 分钟 1 点；10 分钟降 2 点；到 0 后不再降
    assert_eq!(satiety_after(Standard, 10, 239_999), Some(10));
    assert_eq!(satiety_after(Standard, 10, 600_000), Some(8));
    assert_eq!(satiety_after(Standard, 3, 60 * 60_000), Some(0));
    // 严格：每 2 分钟 1 点；10 分钟降 5 点
    assert_eq!(satiety_after(Strict, 10, 600_000), Some(5));
    // 分段与一次推进一致
    let a = satiety_after(Standard, 10, 480_000).unwrap();
    assert_eq!(a, 8);
    assert!(regen_active(Standard, Some(1)) && !regen_active(Standard, Some(0)));
    assert!(regen_active(Relaxed, None) && regen_active(Strict, Some(0)));
    assert_eq!(dish_satiety(Strict, 40), 30);
    assert_eq!(dish_satiety(Standard, 40), 40);
    // 严格周期 150%：基础 60000 毫秒、长势 0 -> 90000
    assert_eq!(stage_ms(60_000, 0, Strict.pacing_percent()), 90_000);
    assert_eq!(stage_ms(60_000, 0, Standard.pacing_percent()), 60_000);
    assert_eq!(
        entry("base:preset_diet_strict")["fields"]["decay_ms"],
        120_000
    );
    assert_eq!(entry("base:preset_diet_relaxed")["fields"]["default"], true);
}

#[test]
fn kitchen_blocks_and_probe() {
    assert_eq!(CABINET_SLOTS, 18);
    assert_eq!(entry("base:cabinet")["fields"]["slots"], 18);
    // 8 份水 = 32 个 1/4 份，煮 32 次后空
    let mut water = sink_fill(0, 100);
    assert_eq!(water, 32);
    for _ in 0..32 {
        water = sink_boil(water).unwrap();
    }
    assert_eq!((water, sink_boil(water)), (0, None));
    assert_eq!(entry("base:sink")["fields"]["capacity_portions"], 8);
    assert_eq!(probe_bands(Climate { temp: 0, humid: 0 }), ("寒", "干"));
    assert_eq!(probe_bands(Climate { temp: 4, humid: 2 }), ("炽", "湿"));
    assert_eq!(probe_bands(Climate { temp: 2, humid: 1 }), ("温", "常"));
}

#[test]
fn atlas_and_scanner() {
    assert_eq!(atlas_cell(true, false, true), AtlasCell::Hidden);
    assert_eq!(atlas_cell(false, false, false), AtlasCell::Hidden);
    assert_eq!(atlas_cell(true, true, false), AtlasCell::Unknown);
    assert_eq!(atlas_cell(true, true, true), AtlasCell::Shown);
    assert!(scanner_reads("seed_bag") && scanner_reads("bee_colony") && scanner_reads("sapling"));
    assert!(!scanner_reads("fish"));
}
