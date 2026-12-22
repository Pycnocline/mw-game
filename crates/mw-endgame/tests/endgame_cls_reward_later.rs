//! 终局后续奖励组玩法验收：读分片、驱动公开接口。期望值由登记册说明列与设计篇手工推导。

use mw_endgame::archive::{Compressor, Material};
use mw_endgame::catalyst::Mode;
use mw_endgame::endgame_cls_reward_later::*;
use mw_endgame::resolver::{Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge};
use mw_endgame::vault_tower::{capacity_units, Tower};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-reward-later";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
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
    let want: BTreeSet<String> = plan[GROUP]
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
    assert_eq!(want.len(), 12);
    let stamps: BTreeSet<String> = (0..6).map(|f| stamp_id(f).unwrap()).collect();
    assert!(stamps.is_subset(&want));
    assert_eq!(stamp_id(6), None);
}

#[test]
fn shard_parameters_match_the_description_column() {
    let f = |id: &str| entry(id)["fields"].clone();
    assert_eq!(f("base:endgame_trophy_low_burn")["max_burn_level"], 2);
    assert_eq!(f("base:endgame_trophy_zero_waste")["streak_batches"], 20);
    assert_eq!(f("base:endgame_trophy_full_atlas")["cores"], 13);
    assert_eq!(f("base:endgame_trophy_tower_full")["layers"], 8);
    assert_eq!(
        f("base:endgame_trophy_steady_resolve")["streak_batches"],
        10
    );
    assert_eq!(f("base:endgame_trophy_low_burn")["stat_bonus"], false);
    // 常量与分片一致。
    assert_eq!(ZERO_WASTE_BATCHES, 20);
    assert_eq!(STEADY_BATCHES, 10);
    assert_eq!(LOW_BURN_MAX_LEVEL, 2);
    assert_eq!(ATLAS_CORES, 13);
}

#[test]
fn manual_pages_unlock_one_by_one() {
    let mut m = Manual::default();
    assert!(!m.can_read(Page::Calculator));
    assert!(m.unlock(Page::Calculator));
    assert!(!m.unlock(Page::Calculator));
    assert!(m.can_read(Page::Calculator) && !m.can_read(Page::StopReasons));
}

#[test]
fn resolver_calculator_matches_hand_numbers() {
    // 压缩 2、时滞 1、稳定 3：功率 1,000 × (1+2+1+3) = 7,000；批时长 600 ÷ 2 = 300 秒。
    let p = resolver_preview(Rings::new(2, 1, 3).unwrap(), 3);
    assert_eq!(p.power_per_s, 7_000);
    assert_eq!(p.batch_ms, 300_000);
    assert_eq!(p.total_ms, 900_000);
    assert_eq!(p.energy, 7_000 * 300 * 3);
    assert_eq!((p.working_ml, p.return_ml), (300_000, 240_000));
}

#[test]
fn fuel_calculator_matches_design_rate_and_the_core() {
    assert_eq!(fuel_per_minute_milli(2, 0), 40_000);
    assert_eq!(fuel_per_minute_milli(1, 5), 9_500);
    assert_eq!(fuel_per_minute_milli(5, 10), 225_000);
    let mut core = Core::new();
    core.feed(1_000);
    core.ignite(2, &Perks::default()).unwrap();
    core.burn(60_000, &Perks::default());
    assert_eq!(core.burned() * 1000, fuel_per_minute_milli(2, 0));
}

#[test]
fn catalyst_calculator_for_ten_batches() {
    assert_eq!(catalyst_preview(Mode::Normal, 10), (10_000, 9_000, 1_000));
    assert_eq!(catalyst_preview(Mode::Converge, 10), (6_000, 5_700, 300));
}

#[test]
fn stop_reason_keys_follow_real_blockers() {
    let kind = SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 10 }],
    };
    let r = Resolver::new(Rings::new(2, 0, 0).unwrap(), 3, kind);
    let intake = Intake {
        samples: 1,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    let b = r.check(&intake).unwrap_err();
    assert_eq!(resolver_reason(&b), "resolver.samples");
    let forge = Forge::new(&[Bay::Smelt]);
    assert_eq!(
        forge_reason(&mw_endgame::star_forge::Blocked::Unlit),
        "star_forge.unlit"
    );
    assert!(forge.chambers[0].order.is_none());
    let c = mw_endgame::catalyst::Blocked::ResidueSpace { missing_ml: 1 };
    assert_eq!(catalyst_reason(&c), "catalyst.residue_space");
}

#[test]
fn low_burn_trophy_needs_levels_never_above_two() {
    let mut t = LowBurn::default();
    t.note_level(1);
    t.note_level(2);
    assert!(t.ingot_made() && t.done());
    let mut t = LowBurn::default();
    t.note_level(2);
    t.note_level(3);
    assert!(!t.ingot_made());
    t.restart();
    t.note_level(2);
    assert!(t.ingot_made());
}

#[test]
fn zero_waste_needs_twenty_in_a_row() {
    let mut s = Streak::new(ZERO_WASTE_BATCHES);
    for _ in 0..19 {
        zero_waste_batch(&mut s, false);
    }
    assert!(!s.done());
    zero_waste_batch(&mut s, true);
    assert_eq!(s.run(), 0);
    for _ in 0..20 {
        zero_waste_batch(&mut s, false);
    }
    assert!(s.done());
}

#[test]
fn steady_resolve_ten_real_batches_and_a_stop_resets() {
    let kind = SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 10 }],
    };
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 3, kind);
    let ok = Intake {
        samples: 1,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    let mut s = Streak::new(STEADY_BATCHES);
    for i in 0..10 {
        assert!(!s.done(), "第 {i} 批前不应完成");
        r.start(&ok).unwrap();
        let (_, batch) = r.advance(600_000, true);
        steady_resolve(&mut s, batch.is_some(), false);
    }
    assert!(s.done());
    // 缺样本：开不了工，算停机。
    let mut s = Streak::new(STEADY_BATCHES);
    s.hit();
    let short = Intake { samples: 0, ..ok };
    steady_resolve(&mut s, false, r.start(&short).is_err());
    assert_eq!(s.run(), 0);
}

fn atlas() -> Vec<Material> {
    // 六族成员数 6、1、2、2、1、1，共 13 颗；每种压 2 份成 1 颗。
    let fam = [0u16, 0, 0, 0, 0, 0, 1, 2, 2, 3, 3, 4, 5];
    fam.iter()
        .enumerate()
        .map(|(i, &family)| Material {
            key: 100 + i as u32,
            target: 2,
            family,
        })
        .collect()
}

#[test]
fn atlas_stamps_and_trophy_follow_round_robin_absorption() {
    let mats = atlas();
    let mut comp = Compressor::new(mats.clone());
    let mut lit = Lit::new(mats);
    let mut stamps = Vec::new();
    // 每 10 毫秒轮流吸收一份：第 n 个时段吸收第 (n−1) mod 13 种，
    // 第 i 种在第 14 + i 个时段攒满 2 份，即 10 × (14 + i) 毫秒。
    for step in 1..=26u64 {
        for made in comp.advance(10, |_| true) {
            for f in lit.observe(&made) {
                stamps.push((f, step * 10));
            }
        }
        assert_eq!(lit.full_atlas(), step == 26, "第 {step} 时段");
    }
    assert_eq!(
        stamps,
        vec![(0, 190), (1, 200), (2, 220), (3, 240), (4, 250), (5, 260)]
    );
    assert_eq!(lit.lit_count(), 13);
    // 再次点亮不会重复发印章。
    let again = comp.advance(260, |_| true);
    assert!(again.iter().all(|m| lit.observe(m).is_empty()));
}

#[test]
fn tower_full_trophy_needs_all_eight_layers_full() {
    let cap8 = capacity_units(8);
    assert_eq!(cap8, 1_000_000_000 * 4u64.pow(7));
    let mut t = Tower::new(8, cap8 - 1);
    assert!(!tower_full_8(&t));
    t.step(1_000, cap8, 0);
    assert!(tower_full_8(&t));
    // 7 层存满不算。
    let mut t7 = Tower::new(7, 0);
    t7.step(1_000, capacity_units(7), 0);
    assert_eq!(t7.stored_units(), capacity_units(7));
    assert!(!tower_full_8(&t7));
}
