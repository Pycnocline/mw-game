//! 抽屉柜内容组玩法验收：读分片，驱动 `logistics_drawers`。
//! 期望值由 Issue 说明列（2,048/1,024/512、加深件最多 3 个、12 格 32 个、只进已有品种）独立推导。

use mw_logistics::logistics_drawers::*;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::collections::{BTreeMap, BTreeSet};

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
    std::fs::read_to_string(data_path("shards/logistics-drawers/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan_text, "logistics-drawers"));
    assert_eq!(shard.len(), 8);
    assert!(std::path::Path::new(&data_path("shards/logistics-drawers/README.md")).is_file());
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    for (id, slots, cap) in [
        ("drawer_1", 1, 2048),
        ("drawer_2", 2, 1024),
        ("drawer_4", 4, 512),
    ] {
        let e = entry_text(&t, &format!("base:{id}"));
        assert!(e.contains(&format!("\"slots\": {slots}")));
        assert!(e.contains(&format!("\"slot_capacity\": {cap}")));
        assert_eq!(base_capacity(slots), Some(cap));
    }
    let hub = entry_text(&t, "base:drawer_hub");
    assert!(hub.contains(&format!("\"range_cells\": {HUB_RANGE}")));
    assert!(hub.contains(&format!("\"max_drawers\": {HUB_MAX_CABINETS}")));
    assert!(entry_text(&t, "base:drawer_depth_kit")
        .contains(&format!("\"max_per_drawer\": {MAX_DEPTH_KITS}")));
}

#[test]
fn base_capacity_per_slot() {
    assert_eq!(base_capacity(3), None);
    assert_eq!(Drawer::new(3), Err(DrawerError::BadSlotCount));
    assert_eq!(Drawer::new(1).unwrap().slot_capacity(), 2048);
    assert_eq!(Drawer::new(2).unwrap().slot_capacity(), 1024);
    assert_eq!(Drawer::new(4).unwrap().slot_capacity(), 512);
}

#[test]
fn depth_kits_double_each_adds_one_base_up_to_three() {
    let mut d = Drawer::new(4).unwrap();
    for (n, want) in [(1, 1024), (2, 1536), (3, 2048)] {
        d.add_depth_kit().unwrap();
        assert_eq!(d.slot_capacity(), want, "after {n} kits");
    }
    assert_eq!(d.add_depth_kit(), Err(DrawerError::TooManyKits));
    assert_eq!(d.insert(1, 5000, false), 2048);
}

#[test]
fn one_kind_uses_one_slot_and_others_take_other_slots() {
    let mut d = Drawer::new(2).unwrap();
    assert_eq!(
        d.give(Stack {
            item: 1,
            count: 1500
        }),
        1024
    );
    assert_eq!(d.count_of(1), 1024);
    assert_eq!(d.give(Stack { item: 2, count: 10 }), 10);
    assert_eq!(d.give(Stack { item: 3, count: 10 }), 0, "both slots in use");
    assert_eq!(d.take(100, &|i| i == 2), Some(Stack { item: 2, count: 10 }));
    assert_eq!(d.give(Stack { item: 3, count: 10 }), 10, "slot freed");
}

fn cabinets(n: usize) -> (Hub, BTreeMap<[i32; 3], Drawer>) {
    let mut hub = Hub::new([0, 0, 0]);
    let mut w = BTreeMap::new();
    for i in 0..n {
        let c = [(i % 13) as i32, (i / 13) as i32, 0];
        hub.connect(c).unwrap();
        w.insert(c, Drawer::new(1).unwrap());
    }
    (hub, w)
}

#[test]
fn hub_range_is_12_and_cap_is_32() {
    let mut hub = Hub::new([10, 0, 0]);
    assert_eq!(hub.connect([22, 0, 0]), Ok(()));
    assert_eq!(hub.connect([23, 0, 0]), Err(DrawerError::OutOfRange));
    assert_eq!(hub.connect([10, -13, 0]), Err(DrawerError::OutOfRange));
    assert_eq!(hub.connect([22, 0, 0]), Err(DrawerError::AlreadyConnected));
    let (mut hub, _) = cabinets(32);
    assert_eq!(hub.members().len(), 32);
    assert_eq!(hub.connect([1, 5, 5]), Err(DrawerError::HubFull));
}

#[test]
fn hub_only_enters_slots_with_the_kind() {
    let (hub, mut w) = cabinets(3);
    assert_eq!(hub.insert(&mut w, 7, 100), 0, "no cabinet holds kind 7");
    w.get_mut(&[1, 0, 0]).unwrap().insert(7, 10, false);
    assert_eq!(hub.insert(&mut w, 7, 100), 100);
    assert_eq!(w[&[1, 0, 0]].count_of(7), 110);
    assert_eq!(w[&[0, 0, 0]].count_of(7), 0);
    assert_eq!(hub.insert(&mut w, 8, 5), 0);
}

#[test]
fn hub_spills_to_next_cabinet_in_order_and_returns_rest() {
    let (hub, mut w) = cabinets(2);
    for c in [[0, 0, 0], [1, 0, 0]] {
        w.get_mut(&c).unwrap().insert(7, 2000, false);
    }
    // 两柜各余 2048 - 2000 = 48，共收 96，其余 4 件留给调用方。
    assert_eq!(hub.insert(&mut w, 7, 100), 96);
    assert_eq!(w[&[0, 0, 0]].count_of(7), 2048);
    assert_eq!(w[&[1, 0, 0]].count_of(7), 2048);
}

#[test]
fn convert_pair_must_be_lossless_both_ways() {
    assert!(ConvertDrawer::new(1, 2, 9, 1000).is_some());
    assert!(ConvertDrawer::new(1, 1, 9, 1000).is_none());
    assert!(ConvertDrawer::new(1, 2, 1, 1000).is_none());
    assert!(ConvertDrawer::new(1, 2, 0, 1000).is_none());
}

#[test]
fn convert_drawer_shares_one_total() {
    let mut c = ConvertDrawer::new(1, 2, 9, 100).unwrap();
    assert_eq!(c.insert(1, 20), 20);
    assert_eq!(c.shown(), (20, 2));
    assert_eq!(c.insert(2, 3), 3);
    assert_eq!(c.total(), 47);
    assert_eq!(c.shown(), (47, 5));
    // 取 5 个大件要 45，够；再取 1 个大件只剩 2，不够。
    assert_eq!(c.extract(2, 5), 5);
    assert_eq!(c.total(), 2);
    assert_eq!(c.extract(2, 1), 0);
    assert_eq!(c.extract(1, 5), 2);
    assert_eq!(c.total(), 0);
    assert_eq!(c.insert(3, 1), 0, "foreign kind");
}

#[test]
fn convert_capacity_caps_the_total_in_whole_items() {
    let mut c = ConvertDrawer::new(1, 2, 9, 100).unwrap();
    assert_eq!(c.insert(1, 95), 95);
    assert_eq!(c.insert(2, 1), 0, "needs 9, only 5 left");
    assert_eq!(c.insert(1, 9), 5);
    assert_eq!(c.total(), 100);
}

/// 物品管一侧的换算抽屉：编号 1 是锭、9 是块，容量 2304 锭。期望值手算。
#[test]
fn pipes_trade_whole_blocks_from_a_conversion_drawer() {
    use mw_logistics::store::{Chest, ItemStore};
    use mw_logistics::Stack;
    let pairs = std::sync::Arc::new(std::collections::BTreeMap::from([(9, 1)]));
    let mut c = Chest::new(1, 2304)
        .with_unique_kind(true)
        .with_conversion(Some(pairs));
    let stack = |item, count| Stack { item, count };
    assert_eq!(c.give(stack(1, 5)), 5);
    assert_eq!(c.give(stack(9, 3)), 3);
    assert_eq!(c.count_of(1), 32);
    // 筛块：32 / 9 = 3 整块，余 5 锭。
    assert_eq!(c.take(64, &|i| i == 9), Some(stack(9, 3)));
    assert_eq!(c.count_of(1), 5);
    assert_eq!(c.take(64, &|i| i == 9), None);
    // 余量 2299，够 255 块。
    assert_eq!(c.give(stack(9, 300)), 255);
    // 不带筛选时按锭出。
    assert_eq!(c.take_any(4), Some(stack(1, 4)));
}
