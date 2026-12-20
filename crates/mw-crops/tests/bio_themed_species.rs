//! 基质作物与含矿蜂巢玩法验收：读分片，驱动 `bio_themed_species` 公开接口。
//! 期望值取自登记册说明列与设计文档验收样例，手工推导。

use mw_crops::bio_themed_species::*;
use mw_crops::{Block, CropTable, Plot, PlotEnv, PlotEvent, PlotState, Soil, Traits};
use mw_genome::{Accum, Climate, Window};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const METALS: [&str; 7] = ["iron", "copper", "tin", "lead", "zinc", "nickel", "gold"];
const CROP_MILLI: [u64; 7] = [600, 550, 550, 500, 500, 450, 300];

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-themed-species/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-themed-species"]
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
    assert_eq!(want.len(), 21);
}

#[test]
fn species_table_and_shard_match_register() {
    for (i, m) in METALS.iter().enumerate() {
        let sp = find_species(&format!("base:seed_ore_{m}")).unwrap();
        assert_eq!(sp.crop, format!("base:crop_ore_{m}"));
        assert_eq!(sp.comb, format!("base:comb_ore_{m}"));
        assert_eq!(sp.ore_block, format!("base:ore_{m}"));
        assert_eq!(u64::from(sp.rate_milli), CROP_MILLI[i]);
        let c = entry(sp.crop);
        assert_eq!(c["fields"]["substrate"], sp.ore_block);
        assert_eq!(c["fields"]["substrate_offset"], -2);
        assert_eq!(c["fields"]["rate_milli"], CROP_MILLI[i]);
        assert_eq!(c["fields"]["cap_items"], 1);
        assert_eq!(c["provisional"], true);
        assert_eq!(entry(sp.seed)["tier"], 2);
        let b = entry(sp.comb);
        assert_eq!(b["fields"]["rate_milli"], 500);
        assert_eq!(b["fields"]["recipes"][0]["outputs"][0][1], 1);
        assert_eq!(b["fields"]["recipes"][0]["byproduct"], "base:tailings");
    }
    assert!(find_species("base:crop_wheat").is_none());
}

fn table_for(sp: &OreSpecies) -> CropTable {
    let w = Window {
        temp: 2,
        temp_tol: 2,
        humid: 1,
        humid_tol: 1,
    };
    let d = ore_crop_def(sp, w, 2, 60_000);
    let json = serde_json::json!({"crops":[{
        "id": d.id, "temp": w.temp, "temp_tol": w.temp_tol, "humid": w.humid,
        "humid_tol": w.humid_tol, "stages": d.stages, "stage_ms": d.stage_ms,
        "rate_milli": d.rate_milli, "produce": d.produce,
        "substrate": d.substrate, "cap_items": d.cap_items}]});
    CropTable::from_json(&json.to_string()).unwrap()
}

fn env(below2: Option<&str>) -> PlotEnv<'_> {
    PlotEnv {
        climate: Climate { temp: 2, humid: 1 },
        watered: true,
        below2,
    }
}

#[test]
fn substrate_must_be_same_ore_two_below() {
    let sp = find_species("base:crop_ore_iron").unwrap();
    let t = table_for(sp);
    let tr = Traits {
        growth: 0,
        fruit: 0,
        resist: 0,
    };
    for wrong in [None, Some("base:ore_copper")] {
        let mut plot = Plot::plant(0, tr, 0);
        let mut soil = Soil { nutrient: 50 };
        let ev = plot.advance_to(1_000, &t, &mut soil, &env(wrong), 100, true);
        assert_eq!(
            ev,
            [PlotEvent::Blocked {
                at_ms: 0,
                why: Block::Substrate("base:ore_iron".into())
            }]
        );
    }
    let mut plot = Plot::plant(0, tr, 0);
    let mut soil = Soil { nutrient: 50 };
    let ev = plot.advance_to(1_000, &t, &mut soil, &env(Some("base:ore_iron")), 100, true);
    assert!(ev.is_empty());
    assert!(matches!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 60_000
        }
    ));
}

#[test]
fn harvest_pays_at_most_one_fines_and_keeps_remainder() {
    // 铁：基础 600，结实 0 即 100%，每次 60,000 累计单位；两次收获 120,000，第 2 次出 1 件余 20,000。
    let sp = find_species("base:crop_ore_iron").unwrap();
    let t = table_for(sp);
    let tr = Traits {
        growth: 0,
        fruit: 0,
        resist: 0,
    };
    let mut plot = Plot::plant(0, tr, 0);
    let mut soil = Soil { nutrient: 100 };
    let e = env(Some("base:ore_iron"));
    // 2 阶段各 60,000 毫秒，成熟于 120,000 毫秒。
    let ev = plot.advance_to(120_000, &t, &mut soil, &e, 100, true);
    assert_eq!(
        ev,
        [PlotEvent::Harvest {
            at_ms: 120_000,
            items: 0,
            discarded: 0
        }]
    );
    let ev = plot.advance_to(240_000, &t, &mut soil, &e, 100, true);
    assert_eq!(
        ev,
        [PlotEvent::Harvest {
            at_ms: 240_000,
            items: 1,
            discarded: 0
        }]
    );
    assert_eq!(plot.remainder(), 20_000);
}

#[test]
fn high_fruit_trait_is_capped_at_one() {
    // 铁：结实 15 即 220%：600 × 220 = 132,000 > 100,000，只出 1 件，舍弃 32,000。
    let sp = find_species("base:crop_ore_iron").unwrap();
    let t = table_for(sp);
    let tr = Traits {
        growth: 0,
        fruit: 15,
        resist: 0,
    };
    let mut plot = Plot::plant(0, tr, 0);
    let mut soil = Soil { nutrient: 100 };
    let ev = plot.advance_to(
        120_000,
        &t,
        &mut soil,
        &env(Some("base:ore_iron")),
        100,
        true,
    );
    assert_eq!(
        ev,
        [PlotEvent::Harvest {
            at_ms: 120_000,
            items: 1,
            discarded: 32_000
        }]
    );
    assert_eq!(plot.remainder(), 0);
}

#[test]
fn comb_budget_cap_and_unthrottled_cycles() {
    // 基础 500、模块合计 220%：每周期加入 110,000，超过 100,000，只产 1 件，舍弃 10,000。
    let mut acc = Accum::default();
    let mut total = 0;
    for _ in 0..10 {
        let p = comb_cycle(&mut acc, 220);
        assert_eq!((p.items, p.discarded), (1, 10_000));
        total += p.items;
    }
    assert_eq!(total, 10);
    // 拆掉 1 个模块：180%，每周期加入 90,000，不触顶，余数保留；两周期共 1 件余 80,000。
    let mut acc = Accum::default();
    let a = comb_cycle(&mut acc, 180);
    assert_eq!((a.items, a.discarded, acc.rem), (0, 0, 90_000));
    let b = comb_cycle(&mut acc, 180);
    assert_eq!((b.items, b.discarded, acc.rem), (1, 0, 80_000));
}
