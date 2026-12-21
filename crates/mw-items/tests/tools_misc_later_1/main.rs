//! 工具与装备零散条目（后期组 1）玩法验收：读分片，驱动 `tools_misc_later_1`。
//! 期望值取自 Issue 说明列（9/25/64 块、18 格、250 毫秒、5 秒、×2、+30%、+50%、每秒 1、16 格等）并手工推导。

mod mechanics;
mod world;

use mw_items::item::ItemId;
use mw_items::tools_misc_later_1::affix::*;
use mw_items::tools_misc_later_1::find::*;
use mw_items::tools_misc_later_1::frame::*;
use mw_items::tools_misc_later_1::gear::*;
use mw_items::tools_misc_later_1::pack::*;
use mw_items::tools_misc_later_1::signal::*;
use serde_json::Value;
use std::collections::BTreeSet;

pub fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn entry(id: &str) -> Value {
    read("shards/tools-misc-later-1/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect()
    };
    let want = ids(&read("shard-plan.json")["tools-misc-later-1"]);
    let entries = read("shards/tools-misc-later-1/shard.json")["entries"].clone();
    let have: BTreeSet<String> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 44);
    assert_eq!(want, have);
    assert_eq!(entries.as_array().unwrap().len(), 44, "id 不重复");
}

#[test]
fn pack_variants() {
    assert_eq!(WORKBENCH_PACK_SLOTS, 18);
    assert_eq!(entry("base:pack_workbench")["fields"]["slots"], 18);
    assert_eq!(WORKBENCH_PACK_GRID, 3);
    assert!(!workbench_pack_placeable());
    assert!(workbench_pack_can_craft(true) && !workbench_pack_can_craft(false));
    assert_eq!(linked_pack_state(true), LinkedState::Open);
    assert_eq!(linked_pack_state(false), LinkedState::Grayed);
    assert!(linked_pack_may_access(true, 2, 2));
    assert!(!linked_pack_may_access(true, 2, 3) && !linked_pack_may_access(false, 2, 2));
    assert_eq!(pack_name("  矿工包 "), Some("矿工包".to_owned()));
    assert_eq!(pack_name("   "), None);
}

#[test]
fn pack_skin_reuses_tint_and_three_patterns() {
    let f = entry("base:ui_pack_skin")["fields"].clone();
    assert_eq!(
        (f["tint_colors"].as_u64(), f["patterns"].as_u64()),
        (Some(8), Some(3))
    );
    assert_eq!(f["separate_item"], false);
    let s = PackSkin::new(Some(3), 2).unwrap();
    assert_eq!(s.tint_key().as_deref(), Some("base:tint_3"));
    assert_eq!(s.pattern(), 2);
    assert!(PackSkin::new(Some(8), 0).is_none() && PackSkin::new(None, 3).is_none());
    assert_eq!(PackSkin::new(None, 0).unwrap().tint_key(), None);
}

#[test]
fn trash_filter_only_when_full_and_never_destroys() {
    let list = ["stone", "dirt"];
    assert!(!should_pick_up(true, &list, &"stone"));
    assert!(should_pick_up(false, &list, &"stone"));
    assert!(should_pick_up(true, &list, &"iron"));
    assert_eq!(
        entry("base:ui_pack_trash_filter")["fields"]["destroys"],
        false
    );
}

#[test]
fn lever_and_ignition_port() {
    let mut l = Lever::default();
    assert!(!l.output());
    assert!(l.toggle() && l.output());
    assert!(!l.toggle() && !l.output());
    let mut p = IgnitionPort::default();
    assert!(!p.burning());
    p.set_signal(true);
    assert_eq!(p.left_ms(), IGNITION_FLAME_MS);
    assert_eq!(IGNITION_FLAME_MS, 5000);
    p.advance(4999);
    assert!(p.burning());
    p.advance(1);
    assert!(!p.burning());
    p.set_signal(true); // 信号保持不再重新点燃
    assert!(!p.burning());
    p.set_signal(false);
    p.set_signal(true);
    p.advance(3000);
    assert_eq!(p.left_ms(), 2000);
    p.set_signal(false);
    p.set_signal(true); // 再触发重置为满，不叠加
    assert_eq!(p.left_ms(), 5000);
    assert_eq!(p.fuel_cost(), 0);
}

#[test]
fn affixes_numbers() {
    let base = Stats {
        hp: 100,
        speed: 10,
        damage: 7,
    };
    let s = apply_stats(base, &[Affix::Sturdy, Affix::Swift, Affix::Heavy]);
    assert_eq!(
        s,
        Stats {
            hp: 200,
            speed: 13,
            damage: 10
        }
    );
    assert_eq!(apply_stats(base, &[Affix::Scorch, Affix::Toxic]), base);
    assert!(fire_immune(&[Affix::Regen, Affix::Fireproof]) && !fire_immune(&[Affix::Scorch]));
    assert_eq!((GUARD_SUMMONS, CLONE_COUNT), (2, 1));
    assert!(clone_triggers(50, 100, false) && !clone_triggers(51, 100, false));
    assert!(!clone_triggers(50, 100, true));
    let mut r = RegenClock::default();
    assert_eq!((r.advance(600), r.advance(600), r.advance(2800)), (0, 1, 3));
    assert_eq!(entry("base:affix_sturdy")["fields"]["hp_mul"], 2);
    assert_eq!(entry("base:affix_swift")["fields"]["speed_pct"], 30);
    assert_eq!(entry("base:affix_heavy")["fields"]["damage_pct"], 50);
}

#[test]
fn elite_rewards_follow_tier() {
    for t in 1..=4u8 {
        let r = EliteReward::new(t).unwrap();
        assert_eq!((r.bag_tier(), r.bag_count()), (t, 1));
        assert_eq!(
            entry(&format!("base:elite_reward_t{t}"))["fields"]["bag_tier"],
            t
        );
    }
    assert!(EliteReward::new(0).is_none() && EliteReward::new(5).is_none());
}

#[test]
fn antidote_ring_blocks_only_poison() {
    assert_eq!(damage_after_antidote(true, DamageKind::Poison, 5), 0);
    assert_eq!(damage_after_antidote(true, DamageKind::Other, 5), 5);
    assert_eq!(damage_after_antidote(false, DamageKind::Poison, 5), 5);
    assert_eq!(entry("base:trinket_antidote_ring")["tier"], 2);
    let (shown, color) = slot_hint(&["ring", "amulet"], "ring");
    assert_eq!(
        (shown, color),
        (vec!["ring", "amulet"], SlotHintColor::Fits)
    );
    assert_eq!(slot_hint(&["ring"], "head").1, SlotHintColor::Misfit);
}

#[test]
fn bedroll_and_sleep_majority() {
    let mut b = Bedroll::default();
    b.unfold();
    assert!(b.unfolded() && !b.changes_respawn());
    assert!(b.wake() && !b.unfolded() && !b.wake());
    assert!(majority_asleep(2, 3) && !majority_asleep(1, 2) && !majority_asleep(1, 3));
    assert!(!majority_asleep(0, 0));
}

#[test]
fn find_item_radius_terminal_and_highlight() {
    let w = ItemId(1);
    let h = |p, items: Vec<ItemId>, networked| Holder {
        pos: p,
        items,
        networked,
    };
    let hs = vec![
        h((16, 0, 0), vec![w], false), // 距离恰为 16，含边界
        h((17, 0, 0), vec![w], false), // 17 格，超出
        h((3, 4, 0), vec![w], true),   // 联网存储
        h((0, 0, 5), vec![ItemId(2)], false),
    ];
    assert_eq!(FIND_RADIUS, 16);
    assert_eq!(find_item((0, 0, 0), &hs, w, false), vec![(16, 0, 0)]);
    assert_eq!(
        find_item((0, 0, 0), &hs, w, true),
        vec![(3, 4, 0), (16, 0, 0)]
    );
    let hl = Highlight::start(1000);
    assert!(hl.active(1000) && hl.active(5999));
    assert!(!hl.active(6000) && !hl.active(999));
    assert_eq!((HIGHLIGHT_MS, FIND_KEY), (5000, 'Y'));
    let bl = [
        ((1, 0, 0), "Oak Log"),
        ((2, 0, 0), "oak plank"),
        ((30, 0, 0), "Oak Log"),
        ((3, 0, 0), "Stone"),
    ];
    assert_eq!(
        find_block((0, 0, 0), 16, &bl, " OAK "),
        vec![(1, 0, 0), (2, 0, 0)]
    );
    assert_eq!(find_block((0, 0, 0), 1, &bl, "oak"), vec![(1, 0, 0)]);
    assert!(find_block((0, 0, 0), 16, &bl, "").is_empty());
}

#[test]
fn frame_shapes_and_layers() {
    assert_eq!(FrameShape::Slab.id(), "base:frame_slab");
    assert_eq!(FrameShape::InnerCorner.id(), "base:frame_inner_corner");
    let d = frame_drop("base:frame_stair", Some("base:stone"));
    assert_eq!(
        (d.frame.as_str(), d.facing.as_deref()),
        ("base:frame_stair", Some("base:stone"))
    );
    assert_eq!(*frame_physics(&1, Some(&9)), 9);
    assert_eq!(*frame_physics(&1, None), 1);
    let mut l = FrameLayer::new();
    assert_eq!(l.layers(), 1);
    let ups = (0..10).filter(|_| l.right_click()).count();
    assert_eq!((ups, l.layers()), (7, 8));
    assert!(FrameLayer::with_layers(0).is_none() && FrameLayer::with_layers(9).is_none());
    assert_eq!(entry("base:frame_layer")["fields"]["layers_max"], 8);
}
