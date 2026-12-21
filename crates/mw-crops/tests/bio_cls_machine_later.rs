//! 农业与生物 · 机器与方块（later）玩法验收：读分片，驱动 `bio_cls_machine_later`。
//! 期望值取自登记册说明列，手工推导。

use mw_crops::bio_cls_machine_later::*;
use mw_crops::{CropTable, Traits};
use mw_genome::{Climate, SeqRoller, SiteView};
use serde_json::Value;
use std::collections::BTreeSet;

mod common;

const GROUP: &str = "bio-cls-machine-later";
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

struct Shard {
    group: String,
    entries: Vec<ShardEntry>,
}

#[derive(Clone)]
struct ShardEntry {
    id: String,
    kind: String,
    provisional: bool,
    fields: Value,
}

fn load() -> Shard {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    Shard {
        group: v["group"].as_str().unwrap().to_owned(),
        entries: v["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| ShardEntry {
                id: e["id"].as_str().unwrap().to_owned(),
                kind: e["kind"].as_str().unwrap().to_owned(),
                provisional: e["provisional"].as_bool().unwrap(),
                fields: e["fields"].clone(),
            })
            .collect(),
    }
}

fn entry(s: &Shard, id: &str) -> ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap().clone()
}

#[test]
fn shard_ids_equal_plan() {
    let s = load();
    assert_eq!(s.group, GROUP);
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = s.entries.iter().map(|e| e.id.clone()).collect();
    assert_eq!(have, want);
    assert_eq!(have.len(), 31);
    assert_eq!(s.entries.len(), 31);
}

#[test]
fn only_proposed_entries_are_provisional() {
    let s = load();
    let prov: Vec<&str> = s
        .entries
        .iter()
        .filter(|e| e.provisional)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(prov.len(), 16);
    for id in ["base:sawmill_t1", "base:feast_table", "base:rain_catcher"] {
        assert!(prov.contains(&id), "{id}");
    }
    for id in ["base:candle", "base:grow_lamp_t1", "base:farm_port_item_t2"] {
        assert!(!prov.contains(&id), "{id}");
    }
    assert!(s.entries.iter().all(|e| e.kind == "block"));
}

#[test]
fn shard_numbers_match_rule_constants() {
    let s = load();
    for sp in [
        MUTAGEN_MAKER,
        LIQUEFIER,
        INJECTOR_ARRAY,
        SAWMILL,
        NURSERY,
        SEED_EXTRACTOR,
        CROP_BREEDER,
        CROP_SYNTH,
        FISH_POND_T3,
    ] {
        let e = entry(&s, sp.id);
        assert_eq!(e.fields["period_ms"], sp.period_ms, "{}", sp.id);
        assert_eq!(e.fields["power_per_s"], sp.power_per_s, "{}", sp.id);
    }
    assert_eq!(entry(&s, "base:cold_cabinet_t1").fields["power_per_s"], 4);
    assert_eq!(entry(&s, "base:grow_lamp_t1").fields["power_per_s"], 2);
    assert_eq!(entry(&s, "base:candle").fields["light"], CANDLE_LIGHT);
    assert_eq!(entry(&s, "base:feast_table").fields["max_portions"], 4);
}

#[test]
fn mutagen_maker_takes_40s_per_unit() {
    assert_eq!(mutagen_batch(5, 5, 39_999), (0, 5, 5));
    assert_eq!(mutagen_batch(5, 5, 40_000), (1, 4, 4));
    assert_eq!(mutagen_batch(5, 5, 200_000), (5, 0, 0));
    assert_eq!(mutagen_batch(5, 2, 400_000), (2, 3, 0));
    assert_eq!(MUTAGEN_MAKER.energy_milli(40_000), 40_000 * 32);
}

#[test]
fn liquefier_doubles_each_item() {
    for k in [
        Protein::RawMeat,
        Protein::Egg,
        Protein::BoneShard,
        Protein::FreshFish,
    ] {
        assert_eq!(liquefy(k, 3), 6);
    }
    let r = &entry(&load(), "base:liquefier_t2").fields["recipes"];
    assert_eq!(r.as_array().unwrap().len(), 4);
    assert_eq!(LIQUEFIER.cycles(100_000), 5);
}

#[test]
fn injector_array_saves_a_fifth_of_carrier() {
    assert_eq!(injector_carrier_eighths(3), Some(12));
    assert_eq!(injector_carrier_eighths(2), None);
    assert_eq!(three_singles_carrier_eighths(), 15);
    assert_eq!(12 * 100, 15 * 80);
    assert_eq!(INJECTOR_ARRAY.cycles(150_000), 1);
    assert_eq!(INJECTOR_ARRAY.energy_milli(150_000), 150_000 * 48);
}

#[test]
fn sawmill_gives_a_quarter_more_planks() {
    assert_eq!(sawmill_planks(4), 5);
    assert_eq!(sawmill_planks(8), 10);
    assert_eq!(SAWMILL.cycles(36_000), 3);
}

struct Open(Climate);
impl SiteView for Open {
    fn climate(&self) -> Climate {
        self.0
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        ""
    }
}

#[test]
fn seed_extractor_gives_plain_seed_of_same_kind() {
    let o = extract_seed(3);
    assert_eq!(o.crop, 3);
    assert_eq!(
        o.traits,
        Traits {
            growth: 0,
            fruit: 0,
            resist: 0
        }
    );
}

#[test]
fn breeder_never_consumes_parents_and_uses_fertilizer() {
    let t: CropTable = common::table();
    let site = Open(common::TEMPERATE);
    let a = (0u16, common::SEED);
    let b = (1u16, common::SEED);
    let mut r = SeqRoller::new(&[9999; 12]);
    let o = breed(&t, a, b, &site, &mut r);
    assert!(o.crop == 0 || o.crop == 1 || usize::from(o.crop) < t.defs.len());
    assert!(o.traits.growth <= 15);
    assert_eq!(breeder_spend(1), Some(0));
    assert_eq!(breeder_spend(0), None);
    assert_eq!(
        entry(&load(), "base:crop_breeder_t3").fields["parents_consumed"],
        false
    );
}

#[test]
fn synth_is_deterministic_and_trait_is_max_minus_one() {
    let t = common::table();
    let site = Open(common::TEMPERATE);
    let wheat = t.index("wheat").unwrap();
    let rye = t.index("rye").unwrap();
    let a = (
        wheat,
        Traits {
            growth: 4,
            fruit: 0,
            resist: 15,
        },
    );
    let b = (
        rye,
        Traits {
            growth: 9,
            fruit: 0,
            resist: 2,
        },
    );
    let first = synthesize(&t, a, b, &site);
    assert_eq!(first, synthesize(&t, a, b, &site));
    let o = first.expect("杂交表应有小麦与黑麦的行");
    assert_eq!(
        o.traits,
        Traits {
            growth: 8,
            fruit: 0,
            resist: 14
        }
    );
    assert_eq!(o.crop, t.index("emmer").unwrap());
    // 无对应行的亲本组合不产出
    assert_eq!(synthesize(&t, a, a, &site), None);
    assert_eq!(SYNTH_FERTILIZER_QUARTERS, 2);
}

#[test]
fn nursery_needs_two_different_saplings_and_water() {
    assert!(nursery_ready("oak", "birch", 1));
    assert!(!nursery_ready("oak", "oak", 4));
    assert!(!nursery_ready("oak", "birch", 0));
    assert_eq!(NURSERY.cycles(180_000), 1);
}

#[test]
fn ponds_trap_tap_and_catcher() {
    // 养鱼塘 3×3：每 6 分钟 1 条，每条吃 1/4 份
    assert_eq!(pond_fish(false, 3, 8, 720_000), (2, 6));
    assert_eq!(pond_fish(false, 3, 1, 3_600_000), (1, 0));
    assert_eq!(pond_fish(false, 2, 8, 720_000), (0, 8));
    // 大型 5×5：每 2 分钟 1 条，每条吃 1/2 份
    assert_eq!(pond_fish(true, 5, 6, 360_000), (3, 0));
    assert_eq!(pond_fish(true, 4, 6, 360_000), (0, 6));
    // 鱼篓：每 10 分钟 1 条，上限 4
    assert_eq!(trap_fish(0, 1_200_000), 2);
    assert_eq!(trap_fish(3, 6_000_000), 4);
    // 汁嘴：每 10 分钟 1/4 份，容量 1 份
    assert_eq!(sap_stored(0, 1_200_000), 2);
    assert_eq!(sap_stored(3, 6_000_000), 4);
    // 集雨桶：只在下雨时进水，容量 4 份
    assert_eq!(rain_catcher_fill(2, 3, false), 2);
    assert_eq!(rain_catcher_fill(2, 3, true), 5);
    assert_eq!(rain_catcher_fill(15, 9, true), 16);
    assert!(!rain_catcher_accepts(false));
}

#[test]
fn farmland_rich_caps_at_200_and_shade_lamp_cover() {
    assert_eq!(rich_fertilize(100, 4), 200);
    assert_eq!(rich_fertilize(190, 4), 200);
    assert_eq!(rich_fertilize(0, 1), 25);
    assert!(shade_covers(1, -1) && !shade_covers(2, 0));
    assert!(night_need_met(false, true) && !night_need_met(false, false));
    assert!(night_need_met(true, false));
    assert!(lamp_covers(3, -3, 0) && !lamp_covers(4, 0, 0));
    assert_eq!(GROW_LAMP.energy_milli(1_000), 2_000);
}

#[test]
fn kitchen_feast_and_ports() {
    assert!(floor_links(4) && !floor_links(5));
    assert_eq!(KITCHEN_BLOCK_CAP, 32);
    assert_eq!(COLD_CABINET_SLOTS, 18);
    assert_eq!(feast_share(4, 3), (3, 1));
    assert_eq!(feast_share(4, 6), (4, 0));
    assert_eq!(feast_share(9, 6), (4, 0));
    assert!(port_allows(Port::Item, Flow::Seed, true));
    assert!(port_allows(Port::Item, Flow::Harvest, false));
    assert!(!port_allows(Port::Item, Flow::Harvest, true));
    assert!(port_allows(Port::Fluid, Flow::Water, true));
    assert!(!port_allows(Port::Fluid, Flow::Seed, true));
}
