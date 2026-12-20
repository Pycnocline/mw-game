//! 注谐自动化玩法验收：读分片，驱动 `magic_automation_arms` 公开接口。
//! 期望值按登记册说明列手工推导（如 3 件 × 500 毫秒 × 每秒 5 能 = 7.5 能），不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_automation_arms::*;
use mw_magic::{Essence, Spectrum};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-automation-arms/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 字段的 JSON 文本，例如 `1024`、`true`、`null`。
fn field(s: &Shard, id: &str, key: &str) -> String {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields.get(key).unwrap().to_string()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-automation-arms").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 6);
    let pattern = s.entries.iter().find(|e| e.id == "base:infusion_pattern");
    assert!(pattern.unwrap().provisional);
}

#[test]
fn data_matches_register_text() {
    let s = shard();
    assert_eq!(field(&s, "base:essence_tank_dense", "capacity"), "1024");
    assert_eq!(field(&s, "base:essence_tank_dense", "output_per_s"), "2");
    for id in [
        "base:infusion_arm_t1",
        "base:infusion_arm_t2",
        "base:infusion_arm_t3",
    ] {
        assert_eq!(field(&s, id, "place_ms"), "500");
        assert_eq!(field(&s, id, "power_per_s"), "5");
    }
    assert_eq!(field(&s, "base:infusion_arm_t2", "pedestal_limit"), "8");
    assert_eq!(field(&s, "base:infusion_arm_t1", "pedestal_limit"), "null");
    assert_eq!(field(&s, "base:infusion_arm_t3", "network_supply"), "true");
    assert_eq!(field(&s, "base:infusion_arm_t2", "network_supply"), "false");
    assert_eq!(DENSE_TANK_CAP, 1024);
    assert_eq!(ARM_PLACE_MS, 500);
}

#[test]
fn dense_tank_caps_at_1024() {
    let mut t = DenseTank::new();
    assert_eq!(t.fill(1000), 1000);
    assert_eq!(t.fill(100), 24);
    assert_eq!(t.stored(), 1024);
    assert_eq!(t.fill(1), 0);
}

#[test]
fn dense_tank_output_is_two_per_second() {
    let mut t = DenseTank::new();
    t.fill(100);
    assert_eq!(t.drain(1000, 50), 2);
    assert_eq!(t.drain(10_000, 50), 20);
    assert_eq!(t.drain(10_000, 5), 5);
    assert_eq!(t.stored(), 100 - 2 - 20 - 5);
}

#[test]
fn dense_tank_split_steps_match_one_step() {
    let mut a = DenseTank::new();
    let mut b = DenseTank::new();
    a.fill(50);
    b.fill(50);
    let one = a.drain(5000, 99);
    let split: u32 = (0..50).map(|_| b.drain(100, 99)).sum();
    assert_eq!(one, 10);
    assert_eq!(split, 10);
    assert_eq!(a.stored(), b.stored());
}

#[test]
fn dense_tank_emptying_stops_at_stored() {
    let mut t = DenseTank::new();
    t.fill(3);
    assert_eq!(t.drain(60_000, 99), 3);
    assert_eq!(t.drain(60_000, 99), 0);
}

fn layout() -> [Option<&'static str>; 8] {
    [
        Some("iron"),
        Some("gold"),
        None,
        None,
        Some("iron"),
        None,
        None,
        None,
    ]
}

#[test]
fn arm_places_one_item_per_500_ms() {
    let mut job = ArmJob::start(ArmTier::T1, &layout()).unwrap();
    assert!(job.advance(499).is_empty());
    assert_eq!(job.advance(1), vec![(1, "iron".to_string())]);
    let rest = job.advance(1000);
    assert_eq!(rest, vec![(2, "gold".to_string()), (5, "iron".to_string())]);
    assert!(job.done());
}

#[test]
fn arm_draws_five_energy_per_second_of_work() {
    let mut job = ArmJob::start(ArmTier::T1, &layout()).unwrap();
    // 3 件 × 500 ms = 1500 ms，5 能每秒 = 7.5 能 = 7500 毫能
    job.advance(5000);
    assert_eq!(job.energy_milli(), 7500);
    job.advance(5000);
    assert_eq!(job.energy_milli(), 7500, "放完后不再耗能");
}

#[test]
fn arm_split_steps_match_one_step() {
    let mut a = ArmJob::start(ArmTier::T2, &layout()).unwrap();
    let mut b = ArmJob::start(ArmTier::T2, &layout()).unwrap();
    let all = a.advance(1500);
    let mut parts = Vec::new();
    for _ in 0..15 {
        parts.extend(b.advance(100));
    }
    assert_eq!(all, parts);
    assert_eq!(a.energy_milli(), b.energy_milli());
}

#[test]
fn tier_abilities_follow_register_text() {
    assert!(!ArmTier::T1.supports_layout_card());
    assert!(ArmTier::T2.supports_layout_card());
    assert_eq!(ArmTier::T2.pedestal_limit(), Some(8));
    assert!(!ArmTier::T2.network_supply());
    assert!(ArmTier::T3.network_supply());
    assert_eq!(ArmTier::T3.id(), "base:infusion_arm_t3");
}

fn card() -> LayoutCard {
    let mut side: [Option<String>; 8] = Default::default();
    side[0] = Some("iron".into());
    side[4] = Some("iron".into());
    side[1] = Some("gold".into());
    side[5] = Some("gold".into());
    LayoutCard { side, required: 60 }
}

#[test]
fn layout_card_guarantees_stability() {
    // 两对相同 → 40 + 2 × 10 = 60，达到要求 60
    let st = card().stability();
    assert_eq!(st.value, 60);
    assert!(st.ok());
    let mut bad = card();
    bad.side[5] = None; // 金座缺对：40 + 10 − 15 = 35
    assert_eq!(bad.stability().value, 35);
    assert_eq!(bad.stability().deficit(), 25);
}

#[test]
fn layout_card_needs_tier_two() {
    assert_eq!(
        card().start(ArmTier::T1).unwrap_err(),
        ArmError::NoLayoutCard
    );
    let mut job = card().start(ArmTier::T2).unwrap();
    assert_eq!(job.advance(2000).len(), 4);
    assert!(job.done());
}

#[test]
fn pattern_reports_shortfall_without_touching_stock() {
    let need = Spectrum::new(&[(Essence::Rigid, 16), (Essence::Heat, 8)]);
    let p = InfusionPattern {
        layout: card(),
        need,
    };
    let stock = Spectrum::new(&[(Essence::Rigid, 10), (Essence::Heat, 8), (Essence::Flow, 5)]);
    let miss = p.shortfall(&stock);
    assert_eq!(miss, Spectrum::new(&[(Essence::Rigid, 6)]));
    assert_eq!(stock[Essence::Rigid], 10);
    assert!(p.shortfall(&need).is_empty());
}
