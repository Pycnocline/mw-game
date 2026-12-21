//! 花能网络（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_flower_mana_network_later::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-flower-mana-network-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn field(id: &str, key: &str) -> serde_json::Value {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    assert!(e.provisional);
    e.fields[key].clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-flower-mana-network-later").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 8);
}

#[test]
fn compost_burner_burns_one_item_a_second_for_15_each() {
    assert_eq!(field("base:compost_burner", "energy_per_item"), 15);
    let mut b = ItemBurner::compost();
    let mut stock = 20;
    // 10 秒烧 10 件，10 × 15 = 150。
    assert_eq!(b.step(10_000, &mut stock), 150);
    assert_eq!(stock, 10);
    // 100 毫秒一步的 100 步与一次 10 秒相同。
    let mut c = ItemBurner::compost();
    let mut s2 = 20;
    let total: u64 = (0..100).map(|_| c.step(100, &mut s2)).sum();
    assert_eq!((total, s2), (150, 10));
    // 库存只有 3 件：10 秒只烧 3 件，45 能量。
    let mut d = ItemBurner::compost();
    let mut s3 = 3;
    assert_eq!(d.step(10_000, &mut s3), 45);
    assert_eq!(s3, 0);
}

#[test]
fn leaf_burner_burns_two_a_second_for_6_each() {
    assert_eq!(field("base:leaf_burner", "max_items_per_s"), 2);
    let mut b = ItemBurner::leaf();
    let mut stock = 100;
    // 3 秒烧 6 件：36 能量；再 500 毫秒烧 1 件：6 能量。
    assert_eq!(b.step(3_000, &mut stock), 36);
    assert_eq!(b.step(500, &mut stock), 6);
    assert_eq!(stock, 93);
}

#[test]
fn burner_and_reactor_split_scarce_waste() {
    // 库存 5，各要 4：各得一半以内 2，余 1 给先到者。
    assert_eq!(contend(5, 4, 4, true), (3, 2));
    assert_eq!(contend(5, 4, 4, false), (2, 3));
    // 库存充足时各得所需。
    assert_eq!(contend(100, 4, 7, true), (4, 7));
    assert_eq!(contend(0, 4, 4, true), (0, 0));
}

fn classic() -> Lattice {
    Lattice::new(&[3], &[2, 3])
}

#[test]
fn lattice_cell_matures_after_five_generations() {
    // 2×2 的方块是稳定图形：每格 3 个邻居存活，起始为第 1 代，第 4 次演化后满 5 代。
    let mut l = classic();
    for (x, y) in [(5, 5), (6, 5), (5, 6), (6, 6)] {
        assert!(l.place(x, y));
    }
    for _ in 0..3 {
        assert_eq!(l.step(), 0);
    }
    assert_eq!(l.step(), 16, "4 格 × 4 能量");
    assert_eq!(l.step(), 16);
    assert_eq!(l.count(), 4);
}

#[test]
fn oscillating_cells_die_and_are_removed() {
    // 竖直闪烁器：中心格一直存活，两端每代换位。只有中心格能满 5 代。
    let mut l = classic();
    for (x, y) in [(6, 5), (6, 6), (6, 7)] {
        l.place(x, y);
    }
    l.step();
    assert!(!l.alive(6, 5), "端点死亡并被移除");
    assert!(l.alive(5, 6) && l.alive(7, 6));
    let energy: Vec<u64> = (0..3).map(|_| l.step()).collect();
    assert_eq!(
        energy,
        vec![0, 0, 4],
        "第 2、3、4 次演化后中心格年龄 3、4、5，第 4 次起产 4 能量"
    );
    assert!(!l.place(13, 0), "13×13 平面之外不能摆");
}

#[test]
fn lattice_core_is_limited_to_one_per_zone() {
    assert!(can_place_lattice(0));
    assert!(!can_place_lattice(1));
    assert_eq!(field("base:lattice_core", "max_per_zone"), 1);
    assert_eq!(field("base:lattice_core", "plane")[0], 13);
}

#[test]
fn long_lens_doubles_range_and_doubles_loss() {
    assert_eq!(field("base:beam_lens_long", "segment_max_len"), 24);
    let mut seg = BeamSegment::default();
    assert_eq!(seg.send(BEAM_BASIC, 12, 100), Some((95, 5)));
    assert_eq!(seg.send(BEAM_BASIC, 13, 100), None, "普通中继最长 12 格");
    assert_eq!(seg.send(BEAM_LONG, 24, 100), Some((90, 10)));
    assert_eq!(seg.send(BEAM_LONG, 25, 100), None);
    // 1/20 带余数：19 + 1 = 20，总损耗 1，与一次发 20 相同。
    let mut a = BeamSegment::default();
    assert_eq!(a.send(BEAM_BASIC, 1, 19), Some((19, 0)));
    assert_eq!(a.send(BEAM_BASIC, 1, 1), Some((0, 1)));
}

#[test]
fn detector_reports_zero_to_fifteen() {
    assert_eq!(detector_signal(0, 100), 0);
    assert_eq!(detector_signal(50, 100), 7);
    assert_eq!(detector_signal(100, 100), 15);
    assert_eq!(detector_signal(500, 100), 15);
    assert_eq!(field("base:beam_detector", "signal_max"), 15);
}

#[test]
fn sink_swallows_surplus_and_turntable_turns_22_5_degrees_per_pulse() {
    assert_eq!(sink_absorb(37), 37);
    let mut t = Turntable::default();
    assert!(t.signal(15));
    assert_eq!(t.heading_deci_deg(), 225);
    assert!(!t.signal(15), "持续高电平不重复算脉冲");
    assert!(!t.signal(0));
    assert!(t.signal(1));
    assert_eq!(t.heading_deci_deg(), 450);
    for _ in 0..14 {
        t.signal(0);
        t.signal(1);
    }
    assert_eq!(t.heading_deci_deg(), 0, "16 个脉冲转满一圈");
    assert_eq!(field("base:beam_turntable", "degrees_per_pulse"), 22.5);
}
