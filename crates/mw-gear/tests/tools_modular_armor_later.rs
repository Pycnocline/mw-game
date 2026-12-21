//! 模块化护甲后期组玩法验收：读分片，驱动 `tools_modular_armor_later`。
//! 期望值取自 Issue 说明列（甲片 2/4/3/2、衬里 100/150/300、2 个改装槽、冷却 5 秒、磨损降 20%），手工推导。

use mw_gear::tools_modular_armor_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "tools-modular-armor-later";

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
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn piece(slot: ArmorSlot, plate: PlateMaterial) -> ArmorPiece {
    let n = slot.plate_count();
    ArmorPiece::assemble(slot, plate, Lining::Leather, Fastener::Plain, n).unwrap()
}

fn full_set(plate: PlateMaterial) -> Vec<ArmorPiece> {
    ArmorSlot::ALL
        .into_iter()
        .map(|s| piece(s, plate))
        .collect()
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
    assert_eq!(want.len(), 33);
    let mut ids: BTreeSet<String> = BTreeSet::new();
    for s in ArmorSlot::ALL {
        ids.insert(s.armor_id());
        for m in PlateMaterial::ALL {
            ids.insert(m.plate_id(s));
        }
    }
    for l in Lining::ALL {
        ids.insert(format!("base:lining_{}", l.key()));
    }
    for f in Fastener::ALL {
        ids.insert(format!("base:fastener_{}", f.key()));
    }
    for m in [
        ArmorMod::Step,
        ArmorMod::Fireproof,
        ArmorMod::Featherfall,
        ArmorMod::Breath,
    ] {
        ids.insert(m.id().to_owned());
    }
    ids.insert("base:armor_set_bonus".into());
    ids.insert("base:wire_mesh".into());
    assert_eq!(ids, want);
}

#[test]
fn step_mod_goes_on_feet_only_and_leaves_fall_alone() {
    let mut feet = piece(ArmorSlot::Feet, PlateMaterial::Bronze);
    assert_eq!(feet.install(ArmorMod::Step), Ok(()));
    let mut head = piece(ArmorSlot::Head, PlateMaterial::Bronze);
    assert_eq!(head.install(ArmorMod::Step), Err(ArmorError::WrongSlot));
    assert!(head.mods.is_empty());
    assert_eq!(STEP_UP_BLOCKS, 1);
    // 只有助跳：坠落伤害不变
    assert_eq!(fall_damage(10, &[feet]), 10);
    let e = entry("base:armor_mod_step");
    assert_eq!(e["tier"], 3);
    assert_eq!(e["fields"]["auto_step_blocks"], 1);
    assert_eq!(e["fields"]["jump_bonus"], 0);
    assert_eq!(e["fields"]["affects_fall"], false);
}

#[test]
fn set_bonus_cuts_wear_by_a_fifth_only_for_four_same_tier_pieces() {
    let set = full_set(PlateMaterial::Steel);
    assert!(set_bonus_active(&set));
    // 10 点磨损 × 80% = 8；5 点 × 80% = 4；1 点向上取整仍是 1
    assert_eq!(wear_with_set_bonus(10, &set), 8);
    assert_eq!(wear_with_set_bonus(5, &set), 4);
    assert_eq!(wear_with_set_bonus(1, &set), 1);
    // 少一件：无加成
    assert!(!set_bonus_active(&set[..3]));
    assert_eq!(wear_with_set_bonus(10, &set[..3]), 10);
    // 档位不同：无加成
    let mut mixed = set.clone();
    mixed[0] = piece(ArmorSlot::Head, PlateMaterial::Titanium);
    assert!(!set_bonus_active(&mixed));
    // 两件同部位凑 4 件：无加成
    let dup = vec![
        set[0].clone(),
        set[0].clone(),
        set[1].clone(),
        set[2].clone(),
    ];
    assert!(!set_bonus_active(&dup));
    let e = entry("base:armor_set_bonus");
    assert_eq!(e["fields"]["wear_reduction_percent"], 20);
    assert_eq!(e["fields"]["combat_stat_bonus"], false);
    assert_eq!(SET_BONUS_WEAR_REDUCTION_PERCENT, 20);
}

#[test]
fn plate_counts_are_2_4_3_2_and_assembly_checks_them() {
    let want = [
        (ArmorSlot::Head, 2),
        (ArmorSlot::Chest, 4),
        (ArmorSlot::Legs, 3),
        (ArmorSlot::Feet, 2),
    ];
    for (s, n) in want {
        assert_eq!(s.plate_count(), n);
        for m in PlateMaterial::ALL {
            let e = entry(&m.plate_id(s));
            assert_eq!(e["fields"]["plates_per_armor"], n);
            assert_eq!(e["provisional"], true);
            assert_eq!(e["tier"], m.tier());
        }
        assert_eq!(entry(&s.armor_id())["fields"]["plates_needed"], n);
    }
    assert_eq!(
        entry("base:plate_head_leather")["fields"]["plates_per_armor"],
        2
    );
    let err = ArmorPiece::assemble(
        ArmorSlot::Chest,
        PlateMaterial::Steel,
        Lining::Cloth,
        Fastener::Steel,
        3,
    );
    assert_eq!(err, Err(ArmorError::NotEnoughPlates { need: 4, have: 3 }));
}

#[test]
fn lining_decides_durability_and_broken_armor_is_kept_then_repaired() {
    assert_eq!(Lining::Leather.durability(), 100);
    assert_eq!(Lining::Cloth.durability(), 150);
    assert_eq!(Lining::WireMesh.durability(), 300);
    for l in Lining::ALL {
        let e = entry(&format!("base:lining_{}", l.key()));
        assert_eq!(e["fields"]["durability"], l.durability());
    }
    let mut a = ArmorPiece::assemble(
        ArmorSlot::Legs,
        PlateMaterial::Bronze,
        Lining::Cloth,
        Fastener::Bronze,
        3,
    )
    .unwrap();
    assert_eq!(a.max_durability(), 150);
    assert_eq!(a.take_wear(200), 150, "磨损不超过耐久上限");
    assert!(a.is_broken());
    assert_eq!(a.repair(50), 50);
    assert!(!a.is_broken());
    assert_eq!(a.remaining(), 50);
    assert_eq!(
        entry("base:armor_legs")["fields"]["keeps_when_broken"],
        true
    );
}

#[test]
fn fasteners_are_registered_one_trait_each() {
    for f in Fastener::ALL {
        let e = entry(&format!("base:fastener_{}", f.key()));
        assert_eq!(e["fields"]["trait_count"], 1);
        assert!(e["fields"]["trait"].is_null(), "特性内容未给，不编");
    }
    assert_eq!(entry("base:fastener_plain")["tier"], 0);
    assert_eq!(entry("base:fastener_titanium")["tier"], 4);
}

#[test]
fn each_armor_has_two_mod_slots() {
    let mut a = piece(ArmorSlot::Feet, PlateMaterial::Steel);
    assert_eq!(MOD_SLOTS, 2);
    assert_eq!(a.install(ArmorMod::Step), Ok(()));
    assert_eq!(a.install(ArmorMod::Fireproof), Ok(()));
    assert_eq!(
        a.install(ArmorMod::Featherfall),
        Err(ArmorError::ModSlotsFull)
    );
    assert_eq!(a.mods, vec![ArmorMod::Step, ArmorMod::Fireproof]);
    for s in ArmorSlot::ALL {
        assert_eq!(entry(&s.armor_id())["fields"]["mod_slots"], 2);
    }
}

#[test]
fn fireproof_absorbs_lava_then_waits_five_seconds() {
    assert_eq!(FIREPROOF_COOLDOWN_MS, 5_000);
    let mut f = Fireproof::default();
    assert!(f.absorb(1_000));
    assert!(!f.absorb(1_001), "冷却中不免疫");
    assert!(!f.absorb(5_999));
    assert!(f.absorb(6_000), "5 秒后再次免疫");
    let e = entry("base:armor_mod_fireproof");
    assert_eq!(e["tier"], 2);
    assert_eq!(e["fields"]["cooldown_s"], 5);
    assert_eq!(e["fields"]["immune"], "lava_contact");
}

#[test]
fn featherfall_halves_fall_damage() {
    let mut boots = piece(ArmorSlot::Feet, PlateMaterial::Leather);
    boots.install(ArmorMod::Featherfall).unwrap();
    assert_eq!(fall_damage(10, &[boots.clone()]), 5);
    assert_eq!(fall_damage(11, &[boots]), 5);
    assert_eq!(fall_damage(0, &[]), 0);
    assert_eq!(
        entry("base:armor_mod_featherfall")["fields"]["fall_damage_percent"],
        50
    );
}

#[test]
fn breath_mod_is_helmet_only_and_has_no_extra_necklace() {
    let mut head = piece(ArmorSlot::Head, PlateMaterial::Steel);
    assert_eq!(head.install(ArmorMod::Breath), Ok(()));
    let mut chest = piece(ArmorSlot::Chest, PlateMaterial::Steel);
    assert_eq!(chest.install(ArmorMod::Breath), Err(ArmorError::WrongSlot));
    let e = entry("base:armor_mod_breath");
    assert_eq!(e["tier"], 3);
    assert_eq!(e["fields"]["slot_only"], "head");
    assert_eq!(e["fields"]["separate_diving_necklace"], false);
    assert!(e["fields"]["underwater_extension"].is_null());
}

#[test]
fn wire_mesh_is_a_t3_lining_material() {
    let e = entry("base:wire_mesh");
    assert_eq!(e["tier"], 3);
    assert_eq!(e["fields"]["lining_material"], true);
    assert!(e["fields"].get("recipes").is_none(), "配方未给，不编");
}
