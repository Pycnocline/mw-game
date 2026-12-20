//! 早期管道内容组玩法验收：读分片，驱动 `logistics_early_pipes`。
//! 期望值由 Issue 说明列（6 项白名单、一包 4 件、20 圈、每秒一次、耗 2 单位）独立推导。

use mw_logistics::belt::{Line, Segment};
use mw_logistics::logistics_early_pipes::*;
use mw_logistics::pipes::Pipes;
use mw_logistics::pump::Power;
use mw_logistics::route::Topology;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Blocked, Cell, Stack};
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
    std::fs::read_to_string(data_path("shards/logistics-early-pipes/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan_text, "logistics-early-pipes"));
    assert_eq!(shard.len(), 20);
    assert!(std::path::Path::new(&data_path("shards/logistics-early-pipes/README.md")).is_file());
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    assert!(entry_text(&t, "base:pipe_sorter").contains("\"list_max\": 6"));
    assert!(entry_text(&t, "base:pipe_extractor")
        .contains(&format!("\"per_pulse_packet_max\": {EXTRACT_PACKET}")));
    let clock = entry_text(&t, "base:clockwork_box");
    assert!(clock.contains("\"max_turns\": 20"));
    assert!(clock.contains("\"release_ms_per_turn\": 1000"));
    assert!(entry_text(&t, "base:small_driver").contains("\"energy_per_pulse\": 2"));
    for tier in 0..8 {
        let e = entry_text(&t, &format!("base:pipe_sealed_t{tier}"));
        assert!(e.contains(&format!("\"tier\": {tier}")));
        assert!(e.contains(&format!("\"same_throughput_as\": \"base:pipe_t{tier}\"")));
    }
}

#[test]
fn sealed_pipe_names_and_speeds() {
    assert_eq!(sealed_name(3).as_deref(), Some("base:pipe_sealed_t3"));
    assert_eq!(sealed_name(8), None);
    // 同档物品管：t0 至 t1 每段 1,000 毫秒，t2 至 t3 500 毫秒，t4 起 250 毫秒，一包 4 件。
    let want = [1000, 1000, 500, 500, 250, 250, 250, 250];
    for (t, ms) in want.iter().enumerate() {
        let s = sealed_segment(t as u8).unwrap();
        assert_eq!((s.service_ms, s.packet), (*ms, 4), "tier {t}");
    }
    assert!(sealed_segment(8).is_none());
}

const A: Cell = [0, 0, 0];
const B: Cell = [1, 0, 0];
const C: Cell = [2, 0, 0];

fn loaded() -> Pipes {
    let mut p = Pipes::default();
    for c in [A, B, C] {
        assert!(p.install(c, Segment::NORMAL));
    }
    let mut src = Chest::new(1, 64);
    src.give(Stack { item: 1, count: 8 });
    p.attach(A, src, None).unwrap();
    p.attach(C, Chest::new(1, 64), Some(0)).unwrap();
    p.send(A, 1, 4).unwrap();
    p.advance(1_999);
    p
}

#[test]
fn open_pipe_scatters_its_cargo_once() {
    let mut p = loaded();
    let Broken::Scattered { segment, cargo } = break_pipe(&mut p, B, false).unwrap() else {
        panic!("open pipe must scatter");
    };
    assert_eq!(segment, Segment::NORMAL);
    assert_eq!(cargo, Some(Stack { item: 1, count: 4 }));
    assert_eq!(p.packets().count(), 0, "cargo left the network");
}

#[test]
fn sealed_pipe_keeps_cargo_and_progress() {
    let mut p = loaded();
    let Broken::Sealed(piece) = break_pipe(&mut p, B, true).unwrap() else {
        panic!("sealed pipe must seal");
    };
    assert_eq!(p.packets().count(), 0);
    // 第一段 1,000 毫秒，在第二段已走 999 毫秒。
    assert_eq!(piece.contents().unwrap().elapsed_ms, 999);
    place_sealed(&mut p, B, piece).unwrap();
    let (at, packet) = p.packets().next().unwrap();
    assert_eq!((at, packet.elapsed_ms, packet.stack.count), (B, 999, 4));
    assert_eq!(p.packets().count(), 1);
}

#[test]
fn faces_follow_pipe_numbering() {
    assert_eq!(face_toward(B, A), Some(0));
    assert_eq!(face_toward(B, [1, -1, 0]), Some(1));
    assert_eq!(face_toward(B, [1, 0, -1]), Some(2));
    assert_eq!(face_toward(B, [1, 0, 1]), Some(3));
    assert_eq!(face_toward(B, [1, 1, 0]), Some(4));
    assert_eq!(face_toward(B, C), Some(5));
    assert_eq!(face_toward(A, C), None, "not adjacent");
    assert_eq!(rotate_face(5), 0);
    assert_eq!(rotate_face(2), 3);
}

#[test]
fn plug_cuts_the_join_from_either_end() {
    let mut p = Pipes::default();
    for c in [A, B, C] {
        p.install(c, Segment::NORMAL);
    }
    let mut plugs = Plugs::default();
    let list = |plugs: &Plugs, cell| {
        let mut out = Vec::new();
        Plugged { inner: &p, plugs }.neighbors(cell, &mut out);
        out.sort();
        out
    };
    assert_eq!(list(&plugs, B), vec![A, C]);
    assert!(plugs.fit(B, 5), "plug B's face toward C");
    assert!(!plugs.fit(B, 5), "already plugged");
    assert!(!plugs.fit(B, 6), "no such face");
    assert_eq!(list(&plugs, B), vec![A]);
    assert_eq!(list(&plugs, C), Vec::<Cell>::new(), "cut seen from C too");
    assert!(plugs.remove(B, 5));
    assert!(!plugs.remove(B, 5));
    assert_eq!(list(&plugs, B), vec![A, C]);
}

#[test]
fn fork_rotates_by_face_number() {
    let mut f = Fork::default();
    let all = |_| true;
    let got: Vec<u8> = (0..7)
        .map(|_| f.choose(&[5, 0, 2], &all).unwrap())
        .collect();
    assert_eq!(got, [0, 2, 5, 0, 2, 5, 0]);
}

#[test]
fn fork_skips_full_exits_and_reports_blocked() {
    let mut f = Fork::default();
    let no2 = |face| face != 2;
    let got: Vec<u8> = (0..4)
        .map(|_| f.choose(&[0, 2, 5], &no2).unwrap())
        .collect();
    assert_eq!(got, [0, 5, 0, 5]);
    assert_eq!(f.choose(&[0, 2], &|_| false), Err(Blocked::ReceiverFull));
    assert_eq!(f.choose(&[], &|_| true), Err(Blocked::NoRoute));
}

#[test]
fn sorter_list_holds_six_items_per_face() {
    let mut s = Sorter::default();
    assert_eq!(s.set_list(1, vec![1, 2, 3, 4, 5, 6]), Ok(()));
    assert_eq!(
        s.set_list(1, vec![1, 2, 3, 4, 5, 6, 7]),
        Err(SorterError::ListTooLong)
    );
    assert_eq!(s.set_list(6, vec![]), Err(SorterError::BadFace));
}

#[test]
fn sorter_sends_listed_items_to_their_face_and_others_to_open_faces() {
    let mut s = Sorter::default();
    s.set_list(1, vec![9]).unwrap();
    let all = |_| true;
    assert_eq!(s.choose(9, &[1, 2, 3], &all), Ok(1));
    assert_eq!(s.choose(9, &[1, 2, 3], &all), Ok(1));
    // 其他品种只走没有清单的出口 2、3，轮流。
    assert_eq!(s.choose(8, &[1, 2, 3], &all), Ok(2));
    assert_eq!(s.choose(8, &[1, 2, 3], &all), Ok(3));
    assert_eq!(s.choose(8, &[1, 2, 3], &all), Ok(2));
    // 列出的出口满了，不改走别处。
    assert_eq!(
        s.choose(9, &[1, 2, 3], &|f| f != 1),
        Err(Blocked::ReceiverFull)
    );
}

struct Grid(u32);

impl Power for Grid {
    fn draw(&mut self, units: u32) -> bool {
        if self.0 >= units {
            self.0 -= units;
            true
        } else {
            false
        }
    }
}

fn stocked(n: u32) -> Chest {
    let mut c = Chest::new(4, 64);
    c.give(Stack { item: 1, count: n });
    c
}

#[test]
fn hand_crank_pulls_one_packet_of_4_per_click() {
    let mut pump = hand_crank();
    let mut line = Line::new(vec![Segment::NORMAL]);
    let mut src = stocked(10);
    let got = pump.pulse(&mut line, &mut src, &mut Grid(0)).unwrap();
    assert_eq!(got.count, EXTRACT_PACKET);
    assert_eq!(src.total(), 6);
    assert_eq!(
        pump.pulse(&mut line, &mut src, &mut Grid(0)),
        Err(Blocked::ReceiverFull),
        "entry still busy: nothing taken"
    );
    assert_eq!(src.total(), 6);
}

#[test]
fn clockwork_takes_20_turns_and_releases_one_per_second() {
    let mut pump = clockwork_box();
    let mut line = Line::new(vec![Segment::NORMAL]);
    let (mut src, mut dst) = (stocked(100), Chest::new(4, 64));
    assert_eq!(
        pump.pulse(&mut line, &mut src, &mut Grid(0)),
        Err(Blocked::NeedsWinding)
    );
    assert_eq!(pump.wind(25, 0), 20, "20 turns at most");
    assert_eq!(pump.wind(1, 0), 0);
    pump.run(5_000, &mut line, &mut src, &mut dst, &mut Grid(0));
    // 1、2、3、4、5 秒各一包，共 5 包 20 件离开柜子。
    assert_eq!(src.total(), 80);
    assert_eq!(dst.total() + line.in_transit(), 20);
}

#[test]
fn small_driver_pulls_every_second_for_2_units() {
    let mut pump = small_driver();
    let mut line = Line::new(vec![Segment::NORMAL]);
    let (mut src, mut dst) = (stocked(100), Chest::new(4, 64));
    let mut grid = Grid(7);
    pump.run(5_000, &mut line, &mut src, &mut dst, &mut grid);
    // 7 单位只够 3 次脉冲（6 单位），第 4 次缺电不抽。
    assert_eq!(grid.0, 1);
    assert_eq!(src.total(), 100 - 3 * 4);
}
