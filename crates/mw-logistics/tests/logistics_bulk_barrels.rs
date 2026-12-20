//! 散货桶内容组玩法验收：读分片，驱动 `logistics_bulk_barrels`。
//! 期望值由 Issue 说明列（4,096 件、每环 +4,096、最多 4 环、确认一次、只能拿一个）独立推导。

use mw_logistics::logistics_bulk_barrels::*;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::collections::BTreeSet;

fn data_path(name: &str) -> String {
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

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(data_path("shards/logistics-bulk-barrels/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan_text, "logistics-bulk-barrels"));
    assert_eq!(shard.len(), 6);
    assert!(std::path::Path::new(&data_path("shards/logistics-bulk-barrels/README.md")).is_file());
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    let barrel = entry_text(&t, "base:barrel");
    assert!(barrel.contains(&format!("\"capacity\": {BASE_CAPACITY}")));
    assert!(barrel.contains("\"kind_lock_closable\": true"));
    let ring = entry_text(&t, "base:barrel_expander");
    assert!(ring.contains(&format!("\"capacity_add\": {EXPANDER_ITEMS}")));
    assert!(ring.contains(&format!("\"max_per_barrel\": {MAX_EXPANDERS}")));
    let hook = entry_text(&t, "base:tool_carry_hook");
    assert!(hook.contains(&format!("\"max_carried\": {MAX_CARRIED}")));
    assert!(hook.contains("\"can_sprint_while_held\": false"));
    assert!(entry_text(&t, "base:overflow_void_kit").contains("\"confirm_kind_once\": true"));
}

#[test]
fn constants_are_the_issue_numbers() {
    assert_eq!(BASE_CAPACITY, 4096);
    assert_eq!(EXPANDER_ITEMS, 4096);
    assert_eq!(MAX_EXPANDERS, 4);
}

#[test]
fn single_kind_4096_items() {
    let mut b = Barrel::new();
    assert_eq!(b.insert(7, 5000), 4096);
    assert_eq!((b.kind(), b.count()), (Some(7), 4096));
    assert_eq!(b.insert(7, 1), 0, "full barrel refuses without a void kit");
    assert_eq!(b.insert(8, 1), 0, "other kind refused");
    assert_eq!(b.destroyed(), 0);
}

#[test]
fn expanders_add_4096_each_up_to_four() {
    let mut b = Barrel::new();
    for n in 1..=4u32 {
        b.add_expander().unwrap();
        assert_eq!(b.capacity(), 4096 * (1 + n));
    }
    assert_eq!(b.capacity(), 20_480);
    assert_eq!(b.add_expander(), Err(BarrelError::TooManyExpanders));
    assert_eq!(b.expanders(), 4);
    assert_eq!(b.insert(1, 30_000), 20_480);
}

#[test]
fn lock_on_keeps_kind_when_emptied() {
    let mut b = Barrel::new();
    b.insert(3, 10);
    assert_eq!(b.extract(10), Some(Stack { item: 3, count: 10 }));
    assert_eq!(b.kind(), Some(3));
    assert_eq!(b.insert(4, 1), 0);
}

#[test]
fn lock_off_forgets_kind_when_emptied() {
    let mut b = Barrel::new();
    b.set_lock_open(true);
    b.insert(3, 10);
    b.extract(4);
    assert_eq!(b.kind(), Some(3), "not empty yet");
    b.extract(100);
    assert_eq!(b.kind(), None);
    assert_eq!(b.insert(4, 2), 2);
    assert_eq!(b.kind(), Some(4));
}

#[test]
fn void_needs_confirming_the_held_kind() {
    let mut b = Barrel::new();
    assert_eq!(
        b.fit_void(5),
        Err(BarrelError::KindMismatch),
        "empty barrel"
    );
    b.insert(5, 4090);
    assert_eq!(b.fit_void(6), Err(BarrelError::KindMismatch));
    b.fit_void(5).unwrap();
    assert_eq!(b.fit_void(5), Err(BarrelError::VoidAlreadyFitted));
    // 余 6 件空位，来 10 件：留 6、毁 4，桶一次吞下全部 10 件。
    assert_eq!(b.insert(5, 10), 10);
    assert_eq!(b.count(), 4096);
    assert_eq!(b.destroyed(), 4);
    assert_eq!(b.insert(5, 100), 100);
    assert_eq!(b.destroyed(), 104);
    assert_eq!(
        b.count(),
        4096,
        "stored + destroyed accounts for every item"
    );
}

#[test]
fn void_does_not_swallow_other_kinds() {
    let mut b = Barrel::new();
    b.insert(5, 1);
    b.fit_void(5).unwrap();
    assert_eq!(b.insert(9, 50), 0);
    assert_eq!(b.destroyed(), 0);
}

#[test]
fn void_confirmation_is_dropped_when_kind_is_forgotten() {
    let mut b = Barrel::new();
    b.set_lock_open(true);
    b.insert(5, 3);
    b.fit_void(5).unwrap();
    b.extract(3);
    assert_eq!(b.void_kit.confirmed(), None);
    b.insert(6, 4096);
    assert_eq!(
        b.insert(6, 1),
        0,
        "needs a fresh confirmation for the new kind"
    );
}

#[test]
fn void_split_is_generic_over_kinds() {
    let mut v = OverflowVoid::default();
    assert_eq!(v.split(2, 10, 6), (6, 0));
    v.fit(2).unwrap();
    assert_eq!(v.split(2, 10, 6), (6, 4));
    assert_eq!(v.split(3, 10, 6), (6, 0));
    assert_eq!(v.split(2, 3, 6), (3, 0));
}

#[test]
fn item_store_trait_matches_direct_calls() {
    let mut b = Barrel::new();
    assert_eq!(b.give(Stack { item: 2, count: 9 }), 9);
    assert_eq!(b.peek(&|_| true), Some(Stack { item: 2, count: 9 }));
    assert_eq!(b.take(4, &|i| i == 3), None);
    assert_eq!(b.take(4, &|i| i == 2), Some(Stack { item: 2, count: 4 }));
    assert_eq!(b.count(), 5);
}

#[test]
fn sealed_barrel_keeps_everything() {
    let mut b = Barrel::new();
    b.add_expander().unwrap();
    b.insert(2, 6000);
    b.fit_void(2).unwrap();
    b.label = Some("矿".into());
    let sealed = b.clone().seal();
    assert_eq!(sealed.count(), 6000);
    assert_eq!(sealed.place(), b);
}

#[test]
fn carrying_blocks_sprint_and_second_pickup() {
    let mut c = CarryState { held: 0 };
    assert!(c.can_sprint());
    c.pick_up().unwrap();
    assert!(!c.can_sprint());
    assert!(c.pick_up().is_err());
    assert_eq!(c.held, 1);
}
