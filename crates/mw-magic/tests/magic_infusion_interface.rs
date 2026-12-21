//! 注谐台与谐罐玩法验收：读分片，驱动 `magic_infusion_interface`。
//! 期望值取自 Issue 说明列（5/10 谐每秒、罐 64 与 256、一罐一种）并手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use mw_magic::magic_infusion_interface::*;
use mw_magic::{Essence, Infusion, Spectrum};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-infusion-interface/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> ShardEntry {
    shard().entries.into_iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-infusion-interface").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 8);
    assert!(s.entries.iter().all(|e| !e.provisional));
}

#[test]
fn table_rates_follow_issue_and_data() {
    assert_eq!(table_rate(1), Some(5));
    assert_eq!(table_rate(2), Some(10));
    assert_eq!(table_rate(3), None, "三级全自动，说明列没有速率");
    assert!(Feeder::for_tier(3).is_none());
    assert_eq!(entry("base:infusion_table_t1").fields["rate_per_s"], 5);
    assert_eq!(entry("base:infusion_table_t2").fields["rate_per_s"], 10);
    let t3 = entry("base:infusion_table_t3");
    assert!(!t3.fields.contains_key("rate_per_s"));
    assert_eq!(entry("base:infusion_table_t3").fields["full_auto"], true);
}

#[test]
fn tank_holds_one_kind_up_to_capacity() {
    let mut t = Tank::normal();
    assert_eq!(t.cap(), 64);
    assert_eq!(t.fill(Essence::Rigid, 60), 0);
    assert_eq!(t.fill(Essence::Flow, 1), 1, "一罐一种");
    assert_eq!(t.fill(Essence::Rigid, 10), 6, "64 封顶");
    assert_eq!(t.content(), Some((Essence::Rigid, 64)));
    assert_eq!(t.drain(64), 64);
    assert_eq!(t.content(), None);
    assert_eq!(t.fill(Essence::Flow, 5), 0, "倒空后可换种");
    let mut big = Tank::reinforced();
    assert_eq!(big.fill(Essence::Heat, 300), 44);
    assert_eq!(big.content(), Some((Essence::Heat, 256)));
    assert_eq!(entry("base:essence_tank").fields["capacity"], 64);
    assert_eq!(
        entry("base:essence_tank_reinforced").fields["capacity"],
        256
    );
}

#[test]
fn t1_feeds_five_per_second() {
    let mut inf = Infusion::new(Spectrum::new(&[(Essence::Rigid, 12)]));
    let mut tank = Tank::normal();
    tank.fill(Essence::Rigid, 64);
    let mut f = Feeder::for_tier(1).unwrap();
    assert!(!f.step(1000, &mut inf, &mut tank));
    assert_eq!(inf.missing()[Essence::Rigid], 7);
    assert_eq!(tank.content(), Some((Essence::Rigid, 59)));
    assert!(!f.step(1000, &mut inf, &mut tank));
    assert_eq!(inf.missing()[Essence::Rigid], 2);
    assert!(f.step(1000, &mut inf, &mut tank), "第三秒只补缺的 2");
    assert_eq!(tank.content(), Some((Essence::Rigid, 52)));
}

#[test]
fn t2_feeds_ten_per_second_and_cuts_time_invariant() {
    let need = Spectrum::new(&[(Essence::Flow, 25)]);
    let (mut a, mut b) = (Infusion::new(need), Infusion::new(need));
    let (mut ta, mut tb) = (Tank::reinforced(), Tank::reinforced());
    ta.fill(Essence::Flow, 100);
    tb.fill(Essence::Flow, 100);
    let (mut fa, mut fb) = (Feeder::for_tier(2).unwrap(), Feeder::for_tier(2).unwrap());
    assert!(!fa.step(2000, &mut a, &mut ta));
    assert_eq!(a.missing()[Essence::Flow], 5, "两秒 20 谐");
    for _ in 0..20 {
        fb.step(100, &mut b, &mut tb);
    }
    assert_eq!((a.missing(), ta.content()), (b.missing(), tb.content()));
    assert_eq!(fa, fb);
    assert!(fa.step(1000, &mut a, &mut ta));
    assert_eq!(ta.content(), Some((Essence::Flow, 75)));
}

#[test]
fn feeder_takes_only_what_the_tank_kind_can_give() {
    let need = Spectrum::new(&[(Essence::Rigid, 4), (Essence::Flow, 4)]);
    let mut inf = Infusion::new(need);
    let mut tank = Tank::normal();
    tank.fill(Essence::Flow, 3);
    let mut f = Feeder::for_tier(2).unwrap();
    assert!(!f.step(1000, &mut inf, &mut tank));
    assert_eq!(
        inf.missing(),
        Spectrum::new(&[(Essence::Rigid, 4), (Essence::Flow, 1)])
    );
    assert_eq!(tank.content(), None, "罐被取空");
    // 空罐不动；换一罐刚后继续，换种的额度不累积。
    assert!(!f.step(1000, &mut inf, &mut tank));
    tank.fill(Essence::Rigid, 4);
    f.step(1000, &mut inf, &mut tank);
    assert_eq!(inf.missing(), Spectrum::new(&[(Essence::Flow, 1)]));
}

#[test]
fn frames_are_decor_only() {
    for t in 1..=3u8 {
        let e = entry(&format!("base:infusion_frame_t{t}"));
        assert_eq!(e.tier, Some(t));
        assert_eq!(e.fields["decor"], true);
        assert_eq!(e.fields["changes_function"], false);
    }
}
