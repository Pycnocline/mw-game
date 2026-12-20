//! 复合线槽内容组玩法验收：读分片，驱动 `logistics_bundled_conduits`。
//! 期望值由 Issue 说明列（4 条、250/500 毫秒、1,000 毫升、0 至 15、减半至 125）独立推导。

use mw_logistics::belt::Line;
use mw_logistics::logistics_bundled_conduits::*;
use mw_logistics::store::Chest;
use mw_logistics::tier::Heat;
use mw_logistics::{Blocked, Stack};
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
    std::fs::read_to_string(data_path("shards/logistics-bundled-conduits/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan_text, "logistics-bundled-conduits"));
    assert_eq!(shard.len(), 14);
    assert!(
        std::path::Path::new(&data_path("shards/logistics-bundled-conduits/README.md")).is_file()
    );
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    let item = entry_text(&t, "base:conduit_item");
    assert!(item.contains(&format!("\"segment_ms\": {ITEM_SEGMENT_MS}")));
    assert!(item.contains(&format!("\"extract_interval_ms\": {EXTRACT_INTERVAL_MS}")));
    let fluid = entry_text(&t, "base:conduit_fluid");
    assert!(fluid.contains(&format!("\"segment_ml\": {FLUID_SEGMENT_ML}")));
    let sig = entry_text(&t, "base:conduit_signal");
    assert!(sig.contains(&format!("\"strength_max\": {MAX_SIGNAL}")));
    assert!(entry_text(&t, "base:conduit_speed_kit").contains("\"max_per_conduit\": 2"));
    assert!(entry_text(&t, "base:conduit").contains("\"max_lanes\": 4"));
    for tier in 0..8 {
        let e = entry_text(&t, &format!("base:conduit_energy_t{tier}"));
        assert!(e.contains(&format!("\"tier\": {tier}")));
        assert!(e.contains(&format!("\"matches_cable\": \"base:cable_t{tier}\"")));
    }
}

#[test]
fn constants_are_the_issue_numbers() {
    assert_eq!(ITEM_SEGMENT_MS, 250);
    assert_eq!(EXTRACT_INTERVAL_MS, 500);
    assert_eq!(FLUID_SEGMENT_ML, 1000);
    assert_eq!(MAX_SIGNAL, 15);
}

#[test]
fn a_cell_holds_one_lane_of_each_kind_at_most_four() {
    let mut b = Bundle::new();
    for l in [Lane::Item, Lane::Fluid, Lane::Energy, Lane::Signal] {
        assert_eq!(b.add_lane(l), Ok(()));
    }
    assert_eq!(b.lane_count(), 4);
    assert_eq!(b.add_lane(Lane::Item), Err(BundleError::LaneTaken));
    assert_eq!(b.lane_count(), 4);
}

#[test]
fn new_lane_feeds_on_every_face_with_channel_one() {
    let mut b = Bundle::new();
    b.add_lane(Lane::Item).unwrap();
    let st = b.lane(Lane::Item).unwrap();
    assert_eq!(st.channel, 1);
    assert_eq!(st.faces, [FaceMode::Feed; 6]);
    b.set_face(Lane::Item, 2, FaceMode::Extract).unwrap();
    assert_eq!(b.lane(Lane::Item).unwrap().faces[2], FaceMode::Extract);
    assert_eq!(b.lane(Lane::Item).unwrap().faces[3], FaceMode::Feed);
    assert_eq!(
        b.set_face(Lane::Item, 6, FaceMode::Feed),
        Err(BundleError::BadFace)
    );
    assert_eq!(
        b.set_face(Lane::Fluid, 0, FaceMode::Feed),
        Err(BundleError::NoLane)
    );
}

#[test]
fn lanes_join_only_on_same_channel_and_cover_changes_nothing() {
    let (mut a, mut b) = (Bundle::new(), Bundle::new());
    a.add_lane(Lane::Item).unwrap();
    b.add_lane(Lane::Item).unwrap();
    assert!(a.joins(&b, Lane::Item));
    assert!(!a.joins(&b, Lane::Fluid));
    b.set_channel(Lane::Item, 2).unwrap();
    assert!(!a.joins(&b, Lane::Item));
    b.set_channel(Lane::Item, 1).unwrap();
    a.cover = true;
    assert!(a.joins(&b, Lane::Item), "cover is look only");
}

#[test]
fn extract_interval_halves_per_kit_down_to_125() {
    let mut b = Bundle::new();
    assert_eq!(b.extract_interval_ms(), 500);
    b.add_speed_kit().unwrap();
    assert_eq!(b.extract_interval_ms(), 250);
    b.add_speed_kit().unwrap();
    assert_eq!(b.extract_interval_ms(), 125);
    assert_eq!(b.add_speed_kit(), Err(BundleError::TooManyKits));
    assert_eq!(b.extract_interval_ms(), 125);
}

#[test]
fn item_lane_moves_a_packet_of_4_per_250ms_segment() {
    let seg = item_segment();
    assert_eq!((seg.service_ms, seg.packet), (250, 4));
    let mut line = Line::new(vec![seg; 3]);
    let mut out = Chest::new(4, 64);
    line.try_insert(Stack { item: 1, count: 4 }).unwrap();
    // 三段共 750 毫秒：749 毫秒时货仍在线上，750 毫秒到出口。
    line.advance(749, &mut mw_logistics::store::Nothing, &mut out);
    assert_eq!(out.total(), 0);
    line.advance(1, &mut mw_logistics::store::Nothing, &mut out);
    assert_eq!(out.total(), 4);
}

#[test]
fn fluid_lane_segment_holds_1000_ml_and_medium_heat() {
    assert_eq!(fluid_segment().capacity_ml, 1000);
    assert_eq!(FLUID_HEAT_RATING, Heat::Warm);
}

#[test]
fn one_fluid_per_channel_at_a_time() {
    let mut f = FluidChannels::default();
    assert_eq!(f.claim(1, 10), Ok(()));
    assert_eq!(f.claim(1, 10), Ok(()));
    assert_eq!(f.claim(1, 11), Err(Blocked::FluidMismatch));
    assert_eq!(f.claim(2, 11), Ok(()), "another channel is free");
    f.release(1);
    assert_eq!(f.claim(1, 11), Ok(()));
}

#[test]
fn energy_conduit_carries_the_matching_cable_tier() {
    let want = [10u64, 30, 90, 270, 810, 2430, 7290, 21870];
    for (t, w) in want.iter().enumerate() {
        let (name, power) = energy_conduit(t as u8).unwrap();
        assert_eq!(name, format!("base:conduit_energy_t{t}"));
        assert_eq!(power, *w);
        assert_eq!(matching_cable(t as u8), format!("base:cable_t{t}"));
    }
    assert!(energy_conduit(8).is_none());
}

#[test]
fn signal_carries_0_to_15_unchanged() {
    for s in 0..=15 {
        assert_eq!(Signal::new(s).unwrap().strength(), s);
    }
    assert_eq!(Signal::new(16), Err(BundleError::SignalTooStrong));
}
