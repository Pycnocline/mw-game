//! Group `world-remote-extractor`: shard coverage, tier timing, medium use and
//! focused composition. Expected numbers are derived from the catalog description.

use mw_oredist::extractor::DepKind;
use mw_oredist::world_remote_extractor::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-remote-extractor";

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

fn kind(name: &str, comp: &[(&str, u32)]) -> DepKind {
    DepKind {
        name: name.into(),
        comp: comp.iter().map(|(n, w)| ((*n).into(), *w)).collect(),
    }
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
    assert_eq!(want.len(), 9);
}

#[test]
fn casings_and_media_ids() {
    assert_eq!(casing_block_id(6), Some("base:extractor_casing_t6"));
    assert_eq!(casing_block_id(7), Some("base:extractor_casing_t7"));
    assert_eq!(casing_block_id(5), None);
    assert_eq!(entry("base:extractor_casing_t7")["tier"], 7);
    assert_eq!(medium_item_id(0), Some("base:item_medium_focus_a"));
    assert_eq!(medium_item_id(2), Some("base:item_medium_focus_c"));
    assert_eq!(medium_item_id(3), None);
}

#[test]
fn tier6_one_block_per_2s_tier7_per_1s() {
    let ctl = entry("base:extractor_controller");
    assert_eq!(ctl["fields"]["interval_ms_by_tier"]["6"], 2000);
    assert_eq!(ctl["fields"]["interval_ms_by_tier"]["7"], 1000);
    assert_eq!(block_interval_ms(6), Some(2000));
    assert_eq!(block_interval_ms(7), Some(1000));
    assert_eq!(block_interval_ms(8), None);
    assert!(Tower::new(5, 0).is_none());

    // 20 秒：能级 6 出 10 块，能级 7 出 20 块。
    let mut a = Tower::new(6, 0).unwrap();
    let mut b = Tower::new(7, 0).unwrap();
    assert_eq!(a.advance(1999).blocks, 0);
    assert_eq!(a.advance(1).blocks, 1);
    a.advance(18_000);
    b.advance(20_000);
    assert_eq!((a.blocks(), b.blocks()), (10, 20));
}

#[test]
fn medium_one_unit_per_ten_blocks_independent_of_step_size() {
    assert_eq!(
        entry("base:extractor_medium_port")["fields"]["blocks_per_unit"],
        10
    );
    // 能级 7，介质 2 份，持续 35 秒：35 块，整批 3 批但只有 2 份料。
    let mut whole = Tower::new(7, 2).unwrap();
    let s = whole.advance(35_000);
    assert_eq!((s.blocks, s.boosted, s.medium_used), (35, 20, 2));
    assert_eq!((whole.medium_used(), whole.medium_left()), (2, 0));

    // 每 700 毫秒推进一次，累计结果相同。
    let mut parts = Tower::new(7, 2).unwrap();
    let (mut blocks, mut boosted, mut used) = (0, 0, 0);
    for _ in 0..50 {
        let s = parts.advance(700);
        blocks += s.blocks;
        boosted += s.boosted;
        used += s.medium_used;
    }
    assert_eq!((blocks, boosted, used), (35, 20, 2));
    assert_eq!(parts, whole);

    // 能级 6，9 块（18 秒）不够一批，不扣料。
    let mut t = Tower::new(6, 5).unwrap();
    let s = t.advance(18_000);
    assert_eq!((s.blocks, s.medium_used, t.medium_left()), (9, 0, 5));
    assert_eq!(t.advance(2000).medium_used, 1);
    assert_eq!(medium_units_for(99), 9);
}

#[test]
fn focus_adds_five_only_to_surveyed_existing_component() {
    for s in ["a", "b", "c"] {
        let e = entry(&format!("base:item_medium_focus_{s}"));
        assert_eq!(e["fields"]["weight_bonus"], 5);
        assert_eq!(e["fields"]["blocks_per_unit"], 10);
    }
    assert_eq!(MEDIUM_WEIGHT, 5);
    let kinds = [
        kind("x", &[("iron", 70), ("tin", 30)]),
        kind("y", &[("iron", 10), ("zinc", 90)]),
        kind("z", &[("gold", 100)]),
    ];
    let full = [true, true, false];
    let w = |f, m| batch_weights(&kinds, &full, f, m);
    // 无介质：iron 80、tin 30、zinc 90，未完整勘测的 z 不参与。
    let base = vec![
        ("iron".to_string(), 80),
        ("tin".into(), 30),
        ("zinc".into(), 90),
    ];
    assert_eq!(w(None, true), base);
    assert_eq!(w(Some("tin"), false), base);
    // 选定 tin 且有介质：tin 加 5。
    assert_eq!(
        w(Some("tin"), true),
        vec![
            ("iron".to_string(), 80),
            ("tin".into(), 35),
            ("zinc".into(), 90)
        ]
    );
    // 选定的成分不存在（gold 只在未勘测类型里）：不凭空加入。
    assert_eq!(w(Some("gold"), true), base);
}
