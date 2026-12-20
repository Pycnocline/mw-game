//! Group `world-excavation-rig`: shard coverage and rig content rules.
//! Expected numbers come from the catalog description column, derived by hand.

use mw_oredist::rig::{cfg, Ev, Run};
use mw_oredist::world_excavation_rig::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-excavation-rig";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}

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
    assert_eq!(want.len(), 24);
}

#[test]
fn tiers_cover_4_8_16_at_1_half_quarter_second() {
    // 说明列：半径 4、8、16，每块 1、0.5、0.25 秒。
    for (tier, radius, ms) in [(2u8, 4i64, 1000u64), (4, 8, 500), (6, 16, 250)] {
        let id = rig_block_id(tier).unwrap();
        let e = entry(id);
        assert_eq!(e["tier"], tier);
        assert_eq!(e["fields"]["radius"], radius);
        assert_eq!(e["fields"]["block_ms"], ms);
        let c = cfg(tier);
        assert_eq!((c.radius, c.block_ms), (radius, ms));
    }
    assert!([0u8, 1, 3, 5, 7].iter().all(|t| rig_block_id(*t).is_none()));
}

#[test]
fn only_ore_inside_square_cover_is_mined() {
    let ore = [[2, 1], [-4, 4], [5, 0], [0, -5], [2, 1], [-4, -4]];
    // 半径 4：(5,0) 与 (0,-5) 在外；重复格去重；结果升序。
    assert_eq!(ore_cells([0, 0], 4, &ore), vec![[-4, -4], [-4, 4], [2, 1]]);
    // 中心偏移后覆盖随之平移。
    assert_eq!(ore_cells([8, 0], 4, &ore), vec![[5, 0]]);
}

#[test]
fn layers_run_down_with_tier_timing() {
    // 半径 4，两层：第一层 3 块，第二层 1 块。每块 1000 毫秒，进层 2000 毫秒。
    let ctl = Controller::new(vec![vec![[3, 3], [1, 1], [2, 2]], vec![[0, 0]]]);
    assert_eq!(ctl.counts(), vec![3, 1]);
    let mut run = Run::new(&cfg(2), &ctl.counts()).unwrap();
    assert_eq!(ctl.status(&run).phase, Phase::Entering);
    let ev = run.advance(2000 + 3 * 1000);
    // 第一层：2000 进入，随后 3000/4000/5000 各采一块。
    assert_eq!(ev.len(), 4);
    assert_eq!(ev[0], (2000, Ev::Enter(1)));
    assert_eq!(ev[3], (5000, Ev::Mined(1, 2)));
    let s = ctl.status(&run);
    assert_eq!((s.layer, s.phase, s.mined), (2, Phase::Entering, 3));
    assert!(!ctl.cleared(&run));
    // 第二层：再 2000 + 1000 毫秒后清空。
    run.advance(3000);
    assert!(ctl.cleared(&run));
    assert_eq!(ctl.status(&run).mined, 4);
    // 原始矿体位置按层记录并升序。
    assert_eq!(ctl.original(1).unwrap(), &[[1, 1], [2, 2], [3, 3]]);
    assert_eq!(ctl.original(0), None);
    assert_eq!(ctl.original(3), None);
}

#[test]
fn drillfluid_every_twenty_blocks() {
    assert_eq!(
        entry("base:rig_drillfluid_port")["fields"]["blocks_per_unit"],
        20
    );
    assert_eq!(drillfluid_due(0), (0, 0));
    assert_eq!(drillfluid_due(19), (0, 19));
    assert_eq!(drillfluid_due(20), (1, 0));
    assert_eq!(drillfluid_due(65), (3, 5));
    // 余块按块累计，分两次推进与一次推进结果一致。
    let (a, ra) = drillfluid_due(13);
    let (b, rb) = drillfluid_due(13 + 27);
    assert_eq!((a, ra, b, rb), (0, 13, 2, 0));
}

#[test]
fn ore_chunk_is_330_micro_and_not_multiplied() {
    for ore in [
        "iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz", "gold", "lead",
        "silver",
    ] {
        let e = entry(&format!("base:item_ore_chunk_{ore}"));
        assert_eq!(e["fields"]["micro"], 330, "{ore}");
        assert_eq!(e["fields"]["delivers_to"], "ore_chain");
    }
    assert_eq!(ore_micro(1), 330);
    assert_eq!(ore_micro(3), 990);
    assert_eq!(ore_micro(100), 33_000);
    assert_eq!(entry("base:rig_output_port")["fields"]["multiplies"], false);
}

#[test]
fn backfill_places_or_records_pending() {
    let rec = &entry("base:item_backfill")["fields"]["recipes"][0];
    assert_eq!(
        rec["inputs"][0],
        serde_json::json!(["base:item_stone_powder", 1])
    );
    assert_eq!(
        rec["outputs"][0],
        serde_json::json!(["base:item_backfill", 1])
    );
    assert_eq!(press_backfill(7), 7);

    // 关闭回填：不放也不记。
    let mut off = BackfillHead::new(false, 5);
    assert!(!off.on_mined([0, 0, 0]));
    assert!(off.pending().is_empty());
    assert_eq!(off.stock(), 5);

    // 开启回填，只有 2 块料，采走 4 个位置：前两个放，后两个进待回填。
    let mut head = BackfillHead::new(true, 2);
    let placed: Vec<bool> = (0..4).map(|i| head.on_mined([i, 0, 0])).collect();
    assert_eq!(placed, [true, true, false, false]);
    assert_eq!(head.pending(), &[[2, 0, 0], [3, 0, 0]]);
    // 补 1 块料：按记录顺序先补第一个位置。
    assert_eq!(head.supply(1), vec![[2, 0, 0]]);
    assert_eq!(head.pending(), &[[3, 0, 0]]);
    // 再补 5 块：清空清单，余 4 块。
    assert_eq!(head.supply(5), vec![[3, 0, 0]]);
    assert!(head.pending().is_empty());
    assert_eq!(head.stock(), 4);
}
