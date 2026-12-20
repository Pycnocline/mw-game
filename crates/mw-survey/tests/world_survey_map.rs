//! 勘测图内容组玩法验收：读分片，驱动 `world_survey_map`。
//! 期望值按设计文档 survey-map.md 的验收样例手工推导，不取自被测实现。

use mw_survey::world_survey_map::*;
use mw_survey::{Entry, Layer, Reading, SiteKey, SiteKind};
use std::collections::BTreeSet;
use std::path::Path;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(shard_path("shards/world-survey-map/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-survey-map");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 10);
    assert!(Path::new(&shard_path("shards/world-survey-map/README.md")).is_file());
}

fn dep(x: i64) -> SiteKey {
    SiteKey {
        kind: SiteKind::Deposit,
        pos: [x, 30, x],
    }
}
fn read(remaining: u32, secs: u64) -> Entry {
    Entry {
        level: 3,
        reading: Some(Reading {
            remaining,
            at_ms: secs * 1000,
        }),
    }
}
fn lvl(level: u8) -> Entry {
    Entry {
        level,
        reading: None,
    }
}

#[test]
fn outcrop_is_generic_until_level_one() {
    let mut l = Layer::default();
    assert_eq!(outcrop_appearance(&l, &dep(1)), Outcrop::Generic);
    l.record(dep(1), lvl(0));
    assert_eq!(outcrop_appearance(&l, &dep(1)), Outcrop::Generic);
    l.record(dep(1), lvl(1));
    assert_eq!(outcrop_appearance(&l, &dep(1)), Outcrop::Main);
}

#[test]
fn survey_pick_records_level_one_without_other_tools() {
    let mut l = Layer::default();
    assert_eq!(pick_mine(&mut l, dep(5), 10_000), Some(1));
    assert_eq!(l.get(&dep(5)), Some(&lvl(1)));
    // 非矿床不记录。
    let field = SiteKey {
        kind: SiteKind::FluidField,
        pos: [0, 0, 0],
    };
    assert_eq!(pick_mine(&mut l, field, 10_000), None);
    assert!(l.get(&field).is_none());
}

#[test]
fn survey_pick_keeps_higher_level_and_updates_reading() {
    let mut l = Layer::default();
    l.record(dep(2), read(1000, 1000));
    // 开采一块：剩余 1000 变 999，读于第 1,600 秒（设计样例同理：900 变 899）。
    assert_eq!(pick_mine(&mut l, dep(2), 1_600_000), Some(3));
    assert_eq!(l.get(&dep(2)), Some(&read(999, 1600)));
}

#[test]
fn table_writes_and_reads_scroll_with_design_sample() {
    // 甲：D 等级 3 剩余 1200 读于第 1000 秒，E 等级 1。乙：D 等级 3 剩余 900 读于 1500 秒，E 等级 2。
    let (d, e) = (dep(10), dep(20));
    let mut a = Layer::default();
    a.record(d, read(1200, 1000));
    a.record(e, lvl(1));
    let mut b = Layer::default();
    b.record(d, read(900, 1500));
    b.record(e, lvl(2));
    let scroll = table_write(&b, 1_600_000);
    let rep = table_read(&mut a, &scroll).unwrap();
    assert_eq!(
        rep,
        MergeReport {
            added: 0,
            raised: 1,
            refreshed: 1
        }
    );
    assert_eq!(a.get(&d), Some(&read(900, 1500)));
    assert_eq!(a.get(&e), Some(&lvl(2)));
    // 再读一次不变，摘要全 0。
    assert_eq!(table_read(&mut a, &scroll).unwrap(), MergeReport::default());
    // 卷上新场地计入 added。
    let mut c = Layer::default();
    assert_eq!(table_read(&mut c, &scroll).unwrap().added, 2);
}

#[test]
fn table_rejects_bad_scroll_and_keeps_layer() {
    let mut l = Layer::default();
    l.record(dep(1), lvl(1));
    let copy = l.clone();
    assert!(table_read(&mut l, &[9, 0, 0]).is_err());
    assert_eq!(l, copy);
}

#[test]
fn same_time_reading_takes_smaller_remaining() {
    let d = dep(3);
    let (mut a, mut b) = (Layer::default(), Layer::default());
    a.record(d, read(520, 2000));
    b.record(d, read(500, 2000));
    table_read(&mut a, &table_write(&b, 0)).unwrap();
    assert_eq!(a.get(&d), Some(&read(500, 2000)));
}

#[test]
fn team_merge_is_order_independent() {
    let (d, e) = (dep(10), dep(20));
    let mut x = Layer::default();
    x.record(d, read(1200, 1000));
    let mut y = Layer::default();
    y.record(d, read(900, 1500));
    y.record(e, lvl(2));
    let mut z = Layer::default();
    z.discover(e);
    let mut one = [x.clone(), y.clone(), z.clone()];
    let mut two = [z, y, x];
    team_merge(&mut one);
    team_merge(&mut two);
    assert_eq!(one[0], one[1]);
    assert_eq!(one[1], one[2]);
    assert_eq!(one[0], two[2]);
    assert_eq!(one[0].get(&d), Some(&read(900, 1500)));
    assert_eq!(one[0].get(&e), Some(&lvl(2)));
}

#[test]
fn map_markers_filter_and_sort() {
    let mut l = Layer::default();
    l.record(dep(9), lvl(2));
    l.record(dep(1), lvl(1));
    let ruin = SiteKey {
        kind: SiteKind::Ruin,
        pos: [0, 0, 0],
    };
    l.discover(ruin);
    let all = map_markers(&l, None, 1);
    assert_eq!(all.len(), 3);
    assert!(all.windows(2).all(|w| w[0].key < w[1].key));
    let deposits = map_markers(&l, Some(SiteKind::Deposit), 2);
    assert_eq!(
        deposits,
        vec![Marker {
            key: dep(9),
            level: 2
        }]
    );
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    assert!(entry_text(&t, "base:tool_pick_survey").contains("\"records_level\": 1"));
    assert!(entry_text(&t, "base:outcrop_generic").contains("\"shown_below_level\": 1"));
    assert!(entry_text(&t, "base:team_beacon").contains("\"multiplayer_only\": true"));
}
