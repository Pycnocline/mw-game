//! 动画门与信号器件玩法验收：读分片，驱动 `tools_animated_doors_later` 公开接口。
//! 期望值取自说明列（大门宽 2 至 8、高 2 至 6；布帘 8 色；定时器 1 至 600 秒）。

use mw_items::tools_animated_doors_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-animated-doors-later/shard.json");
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
    let want: BTreeSet<String> = plan["tools-animated-doors-later"]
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
    assert_eq!(want.len(), 22);
}

fn rect(w: i32, h: i32) -> Vec<(i32, i32)> {
    (0..w)
        .flat_map(|x| (0..h).map(move |y| (x + 5, y)))
        .collect()
}

#[test]
fn gate_segment_sizes_match_shard() {
    let f = &entry("base:gate_segment")["fields"];
    assert_eq!(f["width"], serde_json::json!([GATE_W_MIN, GATE_W_MAX]));
    assert_eq!(f["height"], serde_json::json!([GATE_H_MIN, GATE_H_MAX]));
    for (w, h) in [(2, 2), (8, 6), (3, 4)] {
        let g = Gate::detect(&rect(w, h)).unwrap();
        assert_eq!((g.width, g.height, g.origin), (w as u32, h as u32, (5, 0)));
        assert_eq!(g.segments(), (w * h) as u32);
    }
    assert_eq!(Gate::detect(&rect(1, 3)), Err(GateError::BadWidth(1)));
    assert_eq!(Gate::detect(&rect(9, 3)), Err(GateError::BadWidth(9)));
    assert_eq!(Gate::detect(&rect(3, 1)), Err(GateError::BadHeight(1)));
    assert_eq!(Gate::detect(&rect(3, 7)), Err(GateError::BadHeight(7)));
    assert_eq!(Gate::detect(&[]), Err(GateError::Empty));
    let mut hole = rect(3, 3);
    hole.retain(|&c| c != (6, 1));
    assert_eq!(Gate::detect(&hole), Err(GateError::NotRectangle));
}

#[test]
fn gate_opens_as_one_structure() {
    let mut g = Gate::detect(&rect(4, 3)).unwrap();
    let cells = rect(4, 3);
    assert!(cells.iter().all(|&c| g.blocks(c)));
    g.set_open(true);
    assert!(cells.iter().all(|&c| !g.blocks(c)));
    assert!(!g.blocks((0, 0)));
}

#[test]
fn curtain_has_eight_dyes_and_no_physics() {
    assert_eq!(entry("base:curtain")["fields"]["dye_colors"], 8);
    assert_eq!(Dye::ALL.len(), 8);
    let mut c = Curtain::new(Dye::Blue);
    assert!(c.blocks_sight() && !c.blocks_movement());
    c.toggle();
    assert!(!c.blocks_sight() && !c.blocks_movement());
    assert_eq!(c.dye, Dye::Blue);
}

#[test]
fn clock_range_and_pulses() {
    assert_eq!(
        entry("base:clock_block")["fields"]["seconds"],
        serde_json::json!([1, 600])
    );
    assert!(Clock::new(0, ClockMode::Pulse).is_none());
    assert!(Clock::new(601, ClockMode::Pulse).is_none());
    let c = Clock::new(5, ClockMode::Pulse).unwrap();
    assert_eq!(c.pulses(0, 4_999), 0);
    assert_eq!(c.pulses(0, 5_000), 1);
    assert_eq!(c.pulses(0, 60_000), 12);
    // 分步推进与一步推进结果一致。
    let stepped: u64 = (0..600).map(|i| c.pulses(i * 100, (i + 1) * 100)).sum();
    assert_eq!(stepped, c.pulses(0, 60_000));
    assert!(Clock::new(600, ClockMode::Level).is_some());
    let l = Clock::new(2, ClockMode::Level).unwrap();
    assert_eq!(
        [l.level(0), l.level(2_000), l.level(4_000)],
        [false, true, false]
    );
}

#[test]
fn plates_and_filters() {
    assert_eq!(PlateFilter::ALL.len(), 4);
    let mut wood = PressurePlate::new(Material::Wood);
    assert!(wood.powered(&[Occupant::Animal]));
    assert!(wood.set_filter(PlateFilter::Hostile));
    assert!(!wood.powered(&[Occupant::Player, Occupant::Animal]));
    assert!(wood.powered(&[Occupant::Hostile]));
    let mut steel = PressurePlate::new(Material::Steel);
    assert!(!steel.set_filter(PlateFilter::All));
    assert!(
        steel.powered(&[Occupant::Player]) && !steel.powered(&[Occupant::Hostile, Occupant::Other])
    );
}

#[test]
fn doors_and_sliding() {
    let mut w = Door::new(Material::Wood);
    assert!(w.interact(false, false) && w.open);
    assert!(!w.set_signal(true));
    let mut s = Door::new(Material::Steel);
    assert!(!s.interact(false, false) && !s.open);
    assert!(s.interact(true, false) && s.open);
    assert!(s.set_signal(false) && !s.open);
    let mut d = SlidingDoor::default();
    d.open();
    assert_eq!(d.close(1), Err(Blocked));
    assert!(d.open);
    assert_eq!(d.close(0), Ok(()));
    assert!(!d.open);
}

#[test]
fn linked_devices() {
    let s = PlayerSensor {
        radius: 5,
        team_only: true,
    };
    assert!(!s.powered(&[(9, false)]));
    assert!(s.powered(&[(25, true)]));
    assert!(!s.powered(&[(26, true)]));
    assert!(WirelessPair::pair(1, 2).is_none());
    let mut p = WirelessPair::pair(3, 3).unwrap();
    p.flip();
    assert!(p.state());
    assert!(phase_frame_passable(true) && !phase_frame_passable(false));
    let mut b = BarsDoor {
        open: false,
        locked: true,
    };
    assert!(!b.toggle() && !b.blocks_sight() && b.blocks_movement());
    b.locked = false;
    assert!(b.toggle() && !b.blocks_movement());
    assert!(saloon_open(true) && !saloon_open(false));
    let mut a = Airlock::default();
    assert!(a.open(0) && !a.open(1) && a.locked(1));
    a.close(0);
    assert!(a.open(1) && a.locked(0));
}
