//! 奖杯后期组玩法验收：读分片，驱动 `tools_trophies_later` 公开接口。
//! 期望值由说明列手工推导。

use mw_items::tools_trophies_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let shard = read("shards/tools-trophies-later/shard.json");
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["tools-trophies-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let entries = shard["entries"].as_array().unwrap();
    let got: BTreeSet<String> = entries
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 19);
    // 16 个奖杯物品的 id 与规则里的种类一一对应。
    let items: BTreeSet<String> = entries
        .iter()
        .filter(|e| e["kind"] == "item")
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let rule: BTreeSet<String> = Trophy::all()
        .iter()
        .map(|t| t.id().unwrap().to_owned())
        .collect();
    assert_eq!(items, rule);
    assert_eq!(rule.len(), 16);
    let tier = |id: &str| entries.iter().find(|e| e["id"] == id).unwrap()["tier"].clone();
    assert_eq!(tier("base:trophy_plinth"), 0);
    assert_eq!(tier("base:trophy_plaque"), 0);
    assert_eq!(tier("base:trophy_drill_max"), 4);
    assert_eq!(tier("base:trophy_first_hover"), 3);
    assert_eq!(tier("base:trophy_shield_block"), 4);
    assert_eq!(tier("base:trophy_tier_t6"), 6);
}

#[test]
fn trophy_ids_roundtrip() {
    for t in Trophy::all() {
        assert_eq!(Trophy::from_id(t.id().unwrap()), Some(t));
    }
    assert_eq!(Trophy::Tier(7).id(), None);
    assert_eq!(Trophy::from_id("base:nothing"), None);
    const { assert!(!TROPHY_GRANTS_STATS) };
}

const DAY: u64 = 24_000;

#[test]
fn milestone_trophies_are_granted_once_with_day_and_owner() {
    let mut b = TrophyBook::new(DAY);
    // 第 2 日（tick 50_000 / 24_000 = 2）首次建成大型结构。
    let a = b.on_event(Event::StructureBuilt, "amy", 50_000).unwrap();
    assert_eq!(
        (a.trophy, a.owner.as_str(), a.day),
        (Trophy::FirstStructure, "amy", 2)
    );
    assert!(b.on_event(Event::StructureBuilt, "bob", 90_000).is_none());
    assert_eq!(b.award(Trophy::FirstStructure).unwrap().owner, "amy");
    for (e, t) in [
        (Event::EliteDefeated, Trophy::FirstElite),
        (Event::VaultOpened, Trophy::FirstVault),
        (Event::BlueprintDone, Trophy::FirstBlueprint),
    ] {
        assert_eq!(b.on_event(e, "amy", 1).unwrap().trophy, t);
        assert!(b.has(t));
    }
}

#[test]
fn threshold_trophies_need_the_condition() {
    let mut b = TrophyBook::new(DAY);
    assert!(b
        .on_event(Event::DrillLevel { level: 4, max: 5 }, "a", 1)
        .is_none());
    assert!(b
        .on_event(Event::DrillLevel { level: 5, max: 5 }, "a", 2)
        .is_some());
    assert!(b
        .on_event(
            Event::Hover {
                height: 9,
                limit: 10
            },
            "a",
            3
        )
        .is_none());
    assert!(b
        .on_event(
            Event::Hover {
                height: 10,
                limit: 10
            },
            "a",
            4
        )
        .is_some());
    assert!(b
        .on_event(Event::ShieldBlock { heavy: false }, "a", 5)
        .is_none());
    assert!(b
        .on_event(Event::ShieldBlock { heavy: true }, "a", 6)
        .is_some());
    // 产量必须严格超过纪录线。
    assert!(b
        .on_event(
            Event::OrderOutput {
                output: 500,
                line: 500
            },
            "a",
            7
        )
        .is_none());
    assert!(b
        .on_event(
            Event::OrderOutput {
                output: 501,
                line: 500
            },
            "a",
            8
        )
        .is_some());
    assert!(b.has(Trophy::DrillMax) && b.has(Trophy::FirstHover));
    assert!(b.has(Trophy::ShieldBlock) && b.has(Trophy::OutputRecord));
}

#[test]
fn tier_trophies_cover_one_to_six_only() {
    let mut b = TrophyBook::new(DAY);
    assert!(b.on_event(Event::TierReached(0), "a", 1).is_none());
    assert!(b.on_event(Event::TierReached(7), "a", 1).is_none());
    assert_eq!(
        b.on_event(Event::TierReached(3), "a", 1).unwrap().trophy,
        Trophy::Tier(3)
    );
    assert!(!b.has(Trophy::Tier(1)));
    assert!(b.on_event(Event::TierReached(3), "a", 2).is_none());
    for t in [1, 2, 4, 5, 6] {
        assert!(b.on_event(Event::TierReached(t), "a", 3).is_some());
    }
}

#[test]
fn challenges_need_enrollment_at_start_and_clean_run() {
    let mut b = TrophyBook::new(DAY);
    let (area, low) = (Challenge::NoAreaBuilder, Challenge::LowEnergy);
    // 没报名：完成了也没有。
    assert!(b.on_event(Event::ChallengeDone(area), "a", 1).is_none());
    // 开局后不能再报名。
    assert!(!b.enroll(area, false));
    assert!(b.enroll(area, true));
    assert!(!b.enroll(area, true));
    assert!(b.enroll(low, true));
    // 违反条件后失去资格。
    b.violate(low);
    assert!(b.on_event(Event::ChallengeDone(low), "a", 2).is_none());
    assert_eq!(
        b.on_event(Event::ChallengeDone(area), "a", 3)
            .unwrap()
            .trophy,
        Trophy::Challenge(area)
    );
    assert!(!b.has(Trophy::Challenge(low)));
}

#[test]
fn plinth_shows_day_and_owner_and_plaque_hides_owner_in_single_player() {
    let mut b = TrophyBook::new(DAY);
    let a = b.on_event(Event::StructureBuilt, "amy", 72_000).unwrap();
    let mut p = Plinth::default();
    assert!(p.view().is_none());
    assert!(p.place(a.clone()).is_none());
    let v = p.view().unwrap();
    assert_eq!(
        (v.trophy, v.day, v.owner.as_str()),
        (Trophy::FirstStructure, 3, "amy")
    );
    let other = b.on_event(Event::EliteDefeated, "bob", 0).unwrap();
    assert_eq!(p.place(other).unwrap(), a);
    assert_eq!(p.take().unwrap().owner, "bob");
    assert!(p.view().is_none());
    assert_eq!(
        plaque_view(&a, true),
        PlaqueView {
            day: 3,
            owner: Some("amy".into())
        }
    );
    assert_eq!(
        plaque_view(&a, false),
        PlaqueView {
            day: 3,
            owner: None
        }
    );
}

fn node(id: &str, parents: &[&str]) -> TreeNode {
    TreeNode {
        id: id.into(),
        parents: parents.iter().map(|s| (*s).into()).collect(),
    }
}

#[test]
fn trophy_tree_colors_arrows_by_state() {
    let nodes = vec![
        node("root", &[]),
        node("a", &["root"]),
        node("b", &["a"]),
        node("c", &["root", "b"]),
    ];
    let done: BTreeSet<String> = ["root".to_owned()].into();
    assert_eq!(node_state(&nodes[0], &done), NodeState::Done);
    assert_eq!(node_state(&nodes[1], &done), NodeState::Available);
    assert_eq!(node_state(&nodes[2], &done), NodeState::Locked);
    assert_eq!(node_state(&nodes[3], &done), NodeState::Locked);
    let arrows = tree_arrows(&nodes, &done);
    let st: Vec<(&str, &str, NodeState)> = arrows
        .iter()
        .map(|a| (a.from.as_str(), a.to.as_str(), a.state))
        .collect();
    assert_eq!(
        st,
        [
            ("root", "a", NodeState::Available),
            ("a", "b", NodeState::Locked),
            ("root", "c", NodeState::Locked),
            ("b", "c", NodeState::Locked),
        ]
    );
    // 完成 a 后：b 变为可解锁，指向 a 的箭头变为已完成。
    let done: BTreeSet<String> = ["root".to_owned(), "a".to_owned()].into();
    let arrows = tree_arrows(&nodes, &done);
    assert_eq!(arrows[0].state, NodeState::Done);
    assert_eq!(arrows[1].state, NodeState::Available);
}

#[test]
fn trophy_tree_view_scrolls_and_zooms_within_bounds() {
    let mut v = TreeView::new((300, 200), 50, 200);
    assert_eq!(v.zoom, 100);
    v.scroll_by(-10, 500);
    assert_eq!(v.scroll, (0, 200));
    v.scroll_by(250, -50);
    assert_eq!(v.scroll, (250, 150));
    v.scroll_by(100, 0);
    assert_eq!(v.scroll.0, 300);
    v.set_zoom(400);
    assert_eq!(v.zoom, 200);
    v.set_zoom(1);
    assert_eq!(v.zoom, 50);
}
