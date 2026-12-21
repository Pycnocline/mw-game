//! 小型发生器与光束传能玩法验收：读分片，驱动 `magic_flower_mana_network`。
//! 期望值取自 Issue 说明列（8 能/秒、每 100 度 1 能、12 格、1/20 损耗等）并手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_flower_mana_network::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-flower-mana-network/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> mw_content::ShardEntry {
    shard().entries.into_iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-flower-mana-network").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 9);
}

#[test]
fn ash_burner_gives_eight_per_second() {
    assert_eq!(ash_burner_milli(true, 1000), 8000);
    assert_eq!(ash_burner_milli(true, 2500), 20_000);
    assert_eq!(ash_burner_milli(false, 1000), 0);
    assert_eq!(entry("base:ash_burner").fields["out_per_s"], 8);
}

#[test]
fn thermal_pile_gives_one_per_hundred_degrees() {
    // 温差 300 度：每秒 3；5 秒共 15 能量。
    assert_eq!(thermal_pile_milli(500, 200, 5000), 15_000);
    assert_eq!(thermal_pile_milli(299, 100, 1000), 1000, "199 度只算 1 档");
    assert_eq!(thermal_pile_milli(150, 100, 1000), 0, "不足 100 度");
    assert_eq!(thermal_pile_milli(100, 300, 1000), 0, "冷侧更高不出");
    assert_eq!(entry("base:thermal_pile").fields["degrees_per_unit"], 100);
}

#[test]
fn decay_stack_burns_one_essence_per_second_at_ten_each() {
    let mut d = ItemBurner::decay(3);
    assert_eq!(d.max_output(), 10);
    // 请求 50/秒，上限 10/秒；2 秒送出 20 能量，烧掉 2 谐。
    assert_eq!(d.draw(50, 2000), 20_000);
    assert_eq!(d.items, 1);
    assert_eq!(d.draw(10, 5000), 10_000, "只剩 1 谐，最多 10 能量");
    assert_eq!(d.items, 0);
    assert_eq!(d.draw(10, 1000), 0);
    let e = entry("base:decay_stack");
    assert_eq!(e.fields["energy_per_item"], 10);
    assert!(!e.provisional);
}

#[test]
fn item_burners_cut_time_invariant() {
    for make in [ItemBurner::chaff, ItemBurner::slag] {
        let (mut a, mut b) = (make(4), make(4));
        let one = a.draw(100, 3000);
        let split: u64 = (0..30).map(|_| b.draw(100, 100)).sum();
        assert_eq!(one, split);
        assert_eq!(a, b);
    }
    assert_eq!(ItemBurner::chaff(1).max_output(), 20);
    assert_eq!(ItemBurner::slag(1).max_output(), 30);
    for (id, per) in [("base:chaff_burner", 20), ("base:slag_stack", 30)] {
        let e = entry(id);
        assert_eq!(e.fields["energy_per_item"], per);
        assert!(e.provisional);
        assert_eq!(e.fields["spacing"], "same_as:base:ash_burner");
    }
}

#[test]
fn relay_loses_a_twentieth_and_keeps_the_remainder() {
    let mut r = Relay::default();
    // 100 输入：损失 5，到 95，无余数。
    assert_eq!(r.pass(100), 95);
    assert_eq!(r.state(), 0);
    // 10 输入：10×19 = 190，190/20 = 9 余 10。
    assert_eq!(r.pass(10), 9);
    assert_eq!(r.state(), 10);
    // 再 10：190 + 10 = 200，恰好 10，余数清零。
    assert_eq!(r.pass(10), 10);
    assert_eq!(r.state(), 0);
    // 长期守恒：20 次各 1，共出 19。
    let mut r = Relay::default();
    let out: u64 = (0..20).map(|_| r.pass(1)).sum();
    assert_eq!(out, 19);
    let saved = Relay::from_state(7);
    assert_eq!(saved.state(), 7);
    assert!(segment_ok(1) && segment_ok(12));
    assert!(!segment_ok(0) && !segment_ok(13));
    assert_eq!(entry("base:beam_relay").fields["max_len"], BEAM_MAX_LEN);
}

#[test]
fn splitter_halves_and_keeps_odd_unit_across_save() {
    let mut s = Splitter::default();
    // 100 → 95 → 各 47，留 1。
    assert_eq!(s.pass(100), (47, 47));
    assert_eq!(s.state(), (0, 1));
    // 存档恢复后继续：再 100 → 95 + 1 = 96 → 各 48，留 0。
    let mut s = Splitter::from_state(0, 1);
    assert_eq!(s.pass(100), (48, 48));
    assert_eq!(s.state(), (0, 0));
    // 总量守恒：输入 N 次后，输出之和 + 镜内留存 + 损耗余数/20 = 0.95 × 输入。
    let mut s = Splitter::default();
    let out: u64 = (0..40)
        .map(|_| {
            let (a, b) = s.pass(3);
            a + b
        })
        .sum();
    let (rem, kept) = s.state();
    assert_eq!((out + kept) * 20 + rem, 40 * 3 * 19);
    let e = entry("base:beam_splitter");
    assert!(e.provisional);
    assert_eq!(
        (e.fields["inputs"].clone(), e.fields["outputs"].clone()),
        (1.into(), 2.into())
    );
}

#[test]
fn research_and_planter_entries() {
    let r = entry("base:research_small_gen");
    assert_eq!(r.fields["unlocks_names"].as_array().unwrap().len(), 6);
    assert_eq!(entry("base:area_planter").tier, Some(2));
    assert_eq!(entry("base:ash_burner").tier, Some(1));
}
