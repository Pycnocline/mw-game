//! 谐质研究（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_essence_research_2::Unlocks;
use mw_magic::magic_essence_research_later::*;
use mw_magic::{Essence, Zone};
use std::collections::BTreeSet;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-essence-research-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> mw_content::ShardEntry {
    shard().entries.into_iter().find(|e| e.id == id).unwrap()
}

fn zone(cap: u64, cur: u64) -> Zone {
    let mut z = Zone::new(cap, 0);
    z.cur = cur;
    z
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-essence-research-later").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 27);
}

#[test]
fn research_entries_list_unlock_names_and_are_not_provisional() {
    let e = entry("base:research_essence_transport");
    assert_eq!(e.fields["unlocks_names"].as_array().unwrap().len(), 6);
    assert!(!e.provisional);
    let e = entry("base:research_craft_auto");
    assert_eq!(e.fields["unlocks_names"][0], "自动谐工作台");
}

#[test]
fn zone_must_hold_a_quarter_of_cap_to_grow() {
    // 上限 1,000：249 不够，250 恰好。
    assert!(!zone_grows(&zone(1_000, 249)));
    assert!(zone_grows(&zone(1_000, 250)));
    assert!(!zone_grows(&zone(0, 0)));
    assert_eq!(entry("base:harmony_wood_log").fields["min_cap_pct"], 25);
}

#[test]
fn sapling_matures_in_eight_minutes_and_drops_one_dust() {
    let mut g = Growth::sapling();
    // 8 分钟 = 480,000 毫秒；区谐场不够的时段不累计。
    assert!(!g.step(240_000, true));
    assert!(!g.step(600_000, false));
    assert_eq!(tree_drop(&g), 0);
    assert!(!g.step(239_999, true));
    assert!(g.step(1, true));
    assert_eq!(tree_drop(&g), 1);
    assert_eq!(
        entry("base:harmony_wood_sapling").fields["mature_ms"],
        480_000
    );
    // 每步 1 秒与一次 480 秒结果一致。
    let mut h = Growth::sapling();
    for _ in 0..480 {
        h.step(1_000, true);
    }
    assert_eq!(h, g);
}

#[test]
fn crops_mature_in_ten_minutes_and_yield_their_essence() {
    let mut g = Growth::crop();
    assert!(harvest(&g, Seed::Rigid).is_none());
    assert!(!g.step(599_999, true));
    assert!(g.step(1, true));
    assert_eq!(harvest(&g, Seed::Rigid), Some((2, Essence::Rigid, 1)));
    assert_eq!(harvest(&g, Seed::Flow), Some((2, Essence::Flow, 1)));
    assert_eq!(harvest(&g, Seed::Blaze), Some((2, Essence::Heat, 1)));
    assert_eq!(harvest(&g, Seed::Decay), Some((2, Essence::Decay, 1)));
    assert_eq!(
        entry("base:crop_seed_decay").fields["harvest"]["essence"],
        "decay"
    );
    assert_eq!(
        entry("base:crop_seed_rigid").fields["harvest"]["harmony_dust"],
        2
    );
}

#[test]
fn milestones_fire_once_each() {
    let mut m = Milestones::default();
    assert_eq!(
        m.record(Event::Extracted),
        Some("base:milestone_first_extract")
    );
    assert_eq!(m.record(Event::Extracted), None);
    assert!(m.has("base:milestone_first_extract"));
    assert!(!m.has("base:milestone_ritual"));
    for e in [
        Event::Infused,
        Event::WandAssembled,
        Event::NetworkOrderDone,
        Event::FieldCorePlaced,
        Event::AltarInfused,
        Event::RitualDone,
    ] {
        let id = m.record(e).unwrap();
        assert!(entry(id).fields["once"].as_bool().unwrap(), "{id}");
    }
}

#[test]
fn stable_run_needs_ten_unbroken_hours() {
    assert_eq!(
        entry("base:milestone_stable_run").fields["duration_ms"],
        36_000_000
    );
    let mut s = StableRun::default();
    // 9 小时后出现一次失稳，计时清零。
    assert!(!s.step(9 * 3_600_000, 0));
    assert!(!s.step(1_000, 1));
    assert_eq!(s.run_ms(), 0);
    // 重新累计：9 小时 59 分 59 秒不够，再 1 秒恰好满 10 小时，只触发一次。
    assert!(!s.step(36_000_000 - 1_000, 0));
    assert!(s.step(1_000, 0));
    assert!(!s.step(3_600_000, 0));
}

#[test]
fn guide_opens_entries_by_research_and_samples_and_hints_gaps() {
    let entries = vec![
        GuideEntry {
            id: "intro".into(),
            research: None,
            sample: None,
        },
        GuideEntry {
            id: "lattice".into(),
            research: Some("base:research_lattice".into()),
            sample: Some("base:harmony_dust".into()),
        },
    ];
    let mut u = Unlocks::default();
    let mut samples = BTreeSet::new();
    let v = guide_view(&entries, &u, &samples);
    assert_eq!(v[0], ("intro".into(), GuideState::Open));
    assert_eq!(
        v[1].1,
        GuideState::Locked {
            research: Some("base:research_lattice".into()),
            sample: Some("base:harmony_dust".into())
        }
    );
    u.grant("base:research_lattice");
    samples.insert("base:harmony_dust".to_string());
    assert_eq!(guide_view(&entries, &u, &samples)[1].1, GuideState::Open);
}

#[test]
fn mortar_and_guide_are_hand_held() {
    assert_eq!(entry("base:mortar_pestle").fields["energy"], 0);
    assert!(entry("base:harmony_guide").fields["hand_held"]
        .as_bool()
        .unwrap());
}
