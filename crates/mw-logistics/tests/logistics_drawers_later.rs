//! 抽屉柜（后期）内容组玩法验收：读分片，驱动 `logistics_drawers_later`。
//! 期望值由 Issue 说明列独立推导：延伸 6 格、上限 32 个、薄型 512/256、
//! 红边只在满格、细条按填充比例、饰边不占连接。

use mw_logistics::logistics_drawers::{Drawer, DrawerError};
use mw_logistics::logistics_drawers_later::*;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::collections::{BTreeMap, BTreeSet};

fn data_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn entry_line(text: &str, id: &str) -> String {
    text.lines()
        .find(|l| l.contains(&format!("\"id\": \"{id}\"")))
        .unwrap()
        .to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(data_path("shards/logistics-drawers-later/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan, "logistics-drawers-later"));
    assert_eq!(shard.len(), 8);
    assert!(std::path::Path::new(&data_path("shards/logistics-drawers-later/README.md")).is_file());
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    assert!(entry_line(&t, "base:drawer_hub_relay")
        .contains(&format!("\"range_add_cells\": {RELAY_EXTENSION}")));
    for (id, slots, cap) in [("drawer_slim_2", 2, 512), ("drawer_slim_4", 4, 256)] {
        let e = entry_line(&t, &format!("base:{id}"));
        assert!(e.contains(&format!("\"slot_capacity\": {cap}")));
        assert_eq!(slim_base_capacity(slots), Some(cap));
    }
}

#[test]
fn slim_capacity_is_half_of_standard() {
    assert_eq!(slim_base_capacity(1), None);
    assert_eq!(slim_base_capacity(3), None);
    assert_eq!(SlimDrawer::new(1), Err(DrawerError::BadSlotCount));
    let mut d = SlimDrawer::new(2).unwrap();
    assert_eq!(d.slot_capacity(), 512);
    assert_eq!(d.insert(7, 600, false), 512);
    // 一个品种占一格，另一格给第二个品种。
    assert_eq!(d.insert(8, 10, false), 10);
    assert_eq!(d.insert(9, 10, false), 0);
    assert_eq!(d.used(), 522);
    for _ in 0..3 {
        d.add_depth_kit().unwrap();
    }
    assert_eq!(d.add_depth_kit(), Err(DrawerError::TooManyKits));
    assert_eq!(d.slot_capacity(), 512 * 4);
    assert_eq!(SlimDrawer::new(4).unwrap().slot_capacity(), 256);
    assert_eq!(SlimDrawer::new(4).unwrap().total_capacity(), 1024);
}

#[test]
fn slim_store_take_and_peek() {
    let mut d = SlimDrawer::new(4).unwrap();
    assert_eq!(
        d.give(Stack {
            item: 5,
            count: 300
        }),
        256
    );
    assert_eq!(d.peek(&|i| i == 5).unwrap().count, 256);
    assert_eq!(d.take(100, &|_| true).unwrap().count, 100);
    assert_eq!(d.count_of(5), 156);
    assert!(d.take(1, &|i| i == 6).is_none());
}

#[test]
fn relay_extends_reach_but_not_the_limit() {
    let mut hub = RelayHub::new([0, 0, 0]);
    assert_eq!(hub.reach(), 12);
    assert_eq!(
        hub.connect([13, 0, 0], Placed::Cabinet),
        Err(DrawerError::OutOfRange)
    );
    hub.add_relay();
    assert_eq!(hub.reach(), 18);
    assert_eq!(hub.connect([18, 0, 0], Placed::Cabinet), Ok(true));
    assert_eq!(
        hub.connect([19, 0, 0], Placed::Cabinet),
        Err(DrawerError::OutOfRange)
    );
    assert_eq!(
        hub.connect([18, 0, 0], Placed::Cabinet),
        Err(DrawerError::AlreadyConnected)
    );
    hub.add_relay();
    assert_eq!(hub.reach(), 24);
    for i in 0..31 {
        hub.connect([i - 15, 0, 0], Placed::Cabinet).unwrap();
    }
    assert_eq!(hub.members().len(), 32);
    assert_eq!(
        hub.connect([0, 0, 20], Placed::Cabinet),
        Err(DrawerError::HubFull)
    );
}

#[test]
fn trim_never_joins_or_counts() {
    let mut hub = RelayHub::new([0, 0, 0]);
    for i in 0..40 {
        assert_eq!(hub.connect([1, i, 0], Placed::Trim), Ok(false));
    }
    assert!(hub.members().is_empty());
    for i in 0..32 {
        hub.connect([i % 12, 0, 0], Placed::Cabinet)
            .unwrap_or(false);
    }
    assert_eq!(hub.connect([5, 5, 5], Placed::Trim), Ok(false));
}

#[test]
fn relay_hub_feeds_existing_kinds_in_both_cabinet_types() {
    let mut hub = RelayHub::new([0, 0, 0]);
    hub.add_relay();
    let mut world: BTreeMap<[i32; 3], Drawer> = BTreeMap::new();
    let mut a = Drawer::new(2).unwrap();
    a.insert(1, 1000, false);
    world.insert([15, 0, 0], a);
    world.insert([2, 0, 0], Drawer::new(2).unwrap());
    hub.connect([15, 0, 0], Placed::Cabinet).unwrap();
    hub.connect([2, 0, 0], Placed::Cabinet).unwrap();
    // 第一格只剩 24 的空位；空柜不收新品种，余量留给调用方。
    assert_eq!(hub.insert(&mut world, 1, 100), 24);
    assert_eq!(hub.insert(&mut world, 2, 5), 0);
    let mut slim: BTreeMap<[i32; 3], SlimDrawer> = BTreeMap::new();
    let mut s = SlimDrawer::new(2).unwrap();
    s.insert(3, 500, false);
    slim.insert([15, 0, 0], s);
    assert_eq!(hub.insert(&mut slim, 3, 100), 12);
}

#[test]
fn gauge_tiers() {
    assert_eq!(gauge(2, 1, 10), None);
    let g0 = gauge(0, 10, 10).unwrap();
    assert!(g0.red_edge);
    assert_eq!(g0.fill_permille, None);
    assert!(!gauge(0, 9, 10).unwrap().red_edge);
    let g1 = gauge(1, 3, 8).unwrap();
    assert!(!g1.red_edge);
    assert_eq!(g1.fill_permille, Some(375));
    assert_eq!(gauge(1, 8, 8).unwrap().fill_permille, Some(1000));
    assert_eq!(gauge(1, 0, 0).unwrap().fill_permille, None);
    assert!(!gauge(1, 0, 0).unwrap().red_edge);
}

#[test]
fn label_key_only_toggles_display() {
    let mut l = Label::default();
    assert_eq!(l.text("ore", 5), Some(("ore", 5)));
    assert!(!l.toggle());
    assert_eq!(l.text("ore", 5), None);
    assert!(l.toggle());
    // 存取不受影响：隐藏时柜体照常收放。
    let mut d = Drawer::new(1).unwrap();
    assert_eq!(d.give(Stack { item: 1, count: 3 }), 3);
}

#[test]
fn frame_bench_changes_look_only() {
    let mut look = Look::default();
    assert_eq!(look.get(Part::Side), None);
    look.set(Part::Side, 11);
    look.set(Part::Front, 12);
    look.set(Part::Edge, 13);
    assert_eq!(
        [Part::Side, Part::Front, Part::Edge].map(|p| look.get(p)),
        [Some(11), Some(12), Some(13)]
    );
    look.set(Part::Front, 99);
    assert_eq!(look.get(Part::Front), Some(99));
    assert_eq!(look.get(Part::Edge), Some(13));
}

#[test]
fn relays_chained_to_the_hub_extend_reach_by_six_each() {
    use std::collections::BTreeSet;
    // 手算：中继在 (1,0,0)、(2,0,0) 与枢纽连成一串，(5,0,0) 不相连。
    let relays: BTreeSet<[i32; 3]> = [[1, 0, 0], [2, 0, 0], [5, 0, 0]].into();
    assert_eq!(relay_reach([0, 0, 0], |c| relays.contains(&c)), 12 + 6 * 2);
    assert_eq!(relay_reach([0, 0, 0], |_| false), 12);
}
