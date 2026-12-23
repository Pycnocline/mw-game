//! 饰品栏玩法验收：读分片，驱动 `tools_accessory_slots`。
//! 期望值取自 Issue 说明列（半径 5/8/12、移速 +10/15/20%、亮度 8、效率 +10/20/30%、坠落减半）。

use mw_coord::Coord;
use mw_gear::tools_accessory_slots::*;
use serde_json::Value;
use std::collections::BTreeSet;

fn shard() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/tools-accessory-slots/shard.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn worn(ids: &[&str]) -> Loadout {
    let mut l = Loadout::default();
    for id in ids {
        l.equip(trinket(&format!("base:trinket_{id}")).unwrap())
            .unwrap();
    }
    l
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: serde_json::Map<String, Value> = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mw-content/data/shard-plan.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| {
                e.as_str()
                    .unwrap_or_else(|| e["id"].as_str().unwrap())
                    .to_owned()
            })
            .collect()
    };
    let want = ids(&plan["tools-accessory-slots"]);
    assert_eq!(want.len(), 16);
    assert_eq!(want, ids(&shard()["entries"]));
}

#[test]
fn magnet_radius_pulls_drops_inside_only() {
    for (n, r) in [(1, 5), (2, 8), (3, 12)] {
        let l = worn(&[&format!("magnet_ring_{n}")]);
        assert_eq!(l.pull_radius(), r);
        assert_eq!(
            entry(&format!("base:trinket_magnet_ring_{n}"))["fields"]["pull_radius"],
            r
        );
        // 正好在半径上被吸，多 1 格不吸；斜向 3-4-0 距离 5。
        let drops = [
            (r as Coord, 0, 0),
            (r as Coord + 1, 0, 0),
            (0, 0, -(r as Coord)),
        ];
        assert_eq!(l.pulled((0, 0, 0), &drops), vec![0, 2]);
    }
    assert_eq!(
        worn(&["magnet_ring_1"]).pulled((0, 0, 0), &[(3, 4, 0), (4, 4, 0)]),
        vec![0]
    );
    assert!(Loadout::default()
        .pulled((0, 0, 0), &[(0, 0, 0)])
        .is_empty());
}

#[test]
fn swift_belt_and_miner_ring_scale_stats() {
    for (n, p) in [(1, 10), (2, 15), (3, 20)] {
        let l = worn(&[&format!("swift_belt_{n}")]);
        assert_eq!(l.speed(4000), 4000 * (100 + p) / 100);
        assert_eq!(
            entry(&format!("base:trinket_swift_belt_{n}"))["fields"]["speed_pct"],
            p
        );
    }
    assert_eq!(worn(&["swift_belt_2"]).speed(4000), 4600);
    // 效率 7：+10% 为 7.7 取 7，+20% 为 8.4 取 8，+30% 为 9.1 取 9。
    assert_eq!(worn(&["miner_ring_1"]).dig_efficiency(7), 7);
    assert_eq!(worn(&["miner_ring_2"]).dig_efficiency(7), 8);
    assert_eq!(worn(&["miner_ring_3"]).dig_efficiency(100), 130);
    assert_eq!(Loadout::default().dig_efficiency(7), 7);
}

#[test]
fn night_visor_raises_brightness_to_eight_never_lowers() {
    let l = worn(&["night_visor"]);
    assert_eq!(l.brightness(2), 8);
    assert_eq!(l.brightness(8), 8);
    assert_eq!(l.brightness(13), 13);
    assert_eq!(Loadout::default().brightness(2), 2);
    assert_eq!(
        entry("base:trinket_night_visor")["fields"]["min_brightness"],
        8
    );
}

#[test]
fn featherfall_halves_fall_damage() {
    let l = worn(&["featherfall_charm"]);
    assert_eq!(
        (l.fall_damage(10), l.fall_damage(7), l.fall_damage(1)),
        (5, 4, 1)
    );
    assert_eq!(Loadout::default().fall_damage(10), 10);
}

#[test]
fn same_class_takes_highest_and_ring_slots_are_two() {
    let mut l = worn(&["miner_ring_1", "miner_ring_3"]);
    assert_eq!(l.effective(CLASS_DIG), Some(30));
    assert_eq!(l.covered(), vec!["base:trinket_miner_ring_1".to_owned()]);
    // 戒指两格已满。
    assert_eq!(
        l.equip(trinket("base:trinket_magnet_ring_1").unwrap()),
        Err(EquipError::Full)
    );
    assert!(l.unequip("base:trinket_miner_ring_1"));
    l.equip(trinket("base:trinket_magnet_ring_1").unwrap())
        .unwrap();
    // 不同效果类各自生效。
    assert_eq!(
        (l.effective(CLASS_DIG), l.effective(CLASS_PULL)),
        (Some(30), Some(5))
    );
    assert!(l.covered().is_empty());
    assert!(!l.unequip("base:trinket_night_visor"));
}

#[test]
fn only_five_slot_kinds_are_accepted() {
    for k in ["head", "necklace", "ring", "belt", "charm"] {
        assert_eq!(SlotKind::parse(k).unwrap().key(), k);
        assert_eq!(entry(&format!("base:slot_{k}"))["kind"], "data");
    }
    assert_eq!(SlotKind::parse("earring"), Err(SlotError("earring".into())));
    assert!(trinket("base:trinket_earring_1").is_none());
    assert_eq!(
        trinket("base:trinket_night_visor").unwrap().slot,
        SlotKind::Head
    );
    // 每件饰品的分片字段与规则声明的槽一致。
    for e in shard()["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        if let Some(t) = trinket(id) {
            assert_eq!(e["fields"]["slot"], t.slot.key(), "{id}");
            assert_eq!(e["fields"]["effect_class"], t.class, "{id}");
        }
    }
}

#[test]
fn breath_gear_scales_max_air_duration() {
    let mut l = Loadout::default();
    assert_eq!(l.breath_ms(15_000), 15_000);
    l.equip(trinket("base:potion_breath").unwrap()).unwrap();
    assert_eq!(l.breath_ms(15_000), 30_000);
    l.equip(trinket("base:module_gill").unwrap()).unwrap();
    assert_eq!(l.breath_ms(15_000), 45_000);
    assert!(l.unequip("base:module_gill"));
    l.equip(trinket("base:armor_mod_breath").unwrap()).unwrap();
    assert_eq!(l.breath_ms(15_000), 45_000);
}
