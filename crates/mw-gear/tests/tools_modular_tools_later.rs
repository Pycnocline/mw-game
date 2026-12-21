//! 模块化工具后期组玩法验收：读分片，驱动 `tools_modular_tools_later`。
//! 期望值取自 Issue 说明列（刃部 2 份、碎片 4 换 1、18 个刃部、2 张纸样、2 个铸模），手工推导。

use mw_gear::tools_modular_tools_later::*;
use mw_gear::{builtin, Part, Pool};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "tools-modular-tools-later";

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

fn tool(shape: LaterShape, blade: &str, handle: &str, binding: &str) -> LaterTool {
    LaterTool {
        shape,
        blade: blade.into(),
        handle: handle.into(),
        binding: binding.into(),
    }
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
    assert_eq!(want.len(), 27);
    let mut ids: BTreeSet<String> = all_blade_ids().into_iter().collect();
    assert_eq!(ids.len(), 18);
    for s in LaterShape::ALL {
        ids.insert(s.tool_id());
        ids.insert(s.pattern_id());
        ids.insert(s.mold_id());
    }
    for id in [
        "base:tool_shard",
        "base:pattern_chest",
        "base:ui_tool_tooltip",
    ] {
        ids.insert(id.into());
    }
    assert_eq!(ids, want);
}

#[test]
fn blade_takes_two_units_and_tier_follows_material() {
    assert_eq!(blade_units(), 2);
    let table = builtin().unwrap();
    let e = entry("base:blade_mattock_wood");
    assert_eq!(e["tier"], 0);
    assert_eq!(e["fields"]["material_units"], 2);
    for id in all_blade_ids() {
        let e = entry(&id);
        let m = e["fields"]["material"].as_str().unwrap();
        assert_eq!(e["tier"], table.get(m).unwrap().tier, "{id}");
        assert_eq!(e["fields"]["material_units"], 2);
    }
    assert_eq!(entry("base:blade_cleaver_tungsten")["tier"], 5);
}

#[test]
fn mattock_digs_soft_blocks_not_rock_and_uses_normal_stats() {
    for c in [
        DigClass::Dirt,
        DigClass::Sand,
        DigClass::Gravel,
        DigClass::Wood,
    ] {
        assert!(mattock_can_dig(c));
    }
    assert!(!mattock_can_dig(DigClass::Rock));
    let e = entry("base:tool_mattock");
    assert_eq!(e["tier"], 2);
    assert_eq!(e["fields"]["cannot_dig"][0], "rock");
    // 青铜刃 + 青铜握柄（120%）+ 青铜箍（50）：400 × 120 / 100 + 50 = 530
    let table = builtin().unwrap();
    let t = tool(LaterShape::Mattock, "bronze", "bronze", "bronze");
    let s = t.stats(&table).unwrap();
    assert_eq!((s.hardness, s.efficiency, s.durability), (2, 6, 530));
    assert!(tool(LaterShape::Mattock, "bronze", "flint", "bronze")
        .stats(&table)
        .is_none());
}

#[test]
fn cleaver_shares_the_melee_slot_with_sword_and_spear() {
    let mut slot = MeleeSlot::default();
    assert_eq!(slot.equip(Melee::Sword), None);
    assert_eq!(slot.equip(Melee::Cleaver), Some(Melee::Sword));
    assert_eq!(slot.equip(Melee::Spear), Some(Melee::Cleaver));
    assert_eq!(slot.held(), Some(Melee::Spear));
    let e = entry("base:tool_cleaver");
    assert_eq!(e["tier"], 3);
    assert_eq!(e["fields"]["melee_slot"], true);
    assert!(e["fields"]["damage"].is_null(), "伤害未给，不编");
}

#[test]
fn patterns_are_t0_and_molds_t2_for_both_shapes() {
    for s in LaterShape::ALL {
        let p = entry(&s.pattern_id());
        assert_eq!(p["tier"], 0);
        assert_eq!(p["fields"]["used_at"], "carving_bench");
        let m = entry(&s.mold_id());
        assert_eq!(m["tier"], 2);
    }
    assert_eq!(LaterShape::Mattock.pattern_id(), "base:pattern_mattock");
    assert_eq!(LaterShape::Cleaver.mold_id(), "base:mold_cleaver");
}

#[test]
fn mold_rules_match_existing_molds() {
    let mut molds = LaterMolds::default();
    let mut pool = Pool::new();
    pool.melt("bronze", 3);
    // 没有铸模不开浇
    assert_eq!(
        molds.cast_blade(&mut pool, "bronze", LaterShape::Mattock),
        Err(MoldError::NoMold)
    );
    // 首次压模要木部件
    assert_eq!(
        molds.press(LaterShape::Mattock, false),
        Err(MoldError::NeedWoodPart)
    );
    assert_eq!(molds.press(LaterShape::Mattock, true), Ok(true));
    assert_eq!(molds.press(LaterShape::Mattock, false), Ok(false));
    assert!(!molds.has(LaterShape::Cleaver));
    // 刃部 2 份：3 份熔池浇一个剩 1 份，再浇不足
    assert_eq!(
        molds.cast_blade(&mut pool, "bronze", LaterShape::Mattock),
        Ok(())
    );
    assert_eq!(pool.micro("bronze"), Part::Blade.cost_micro() / 2);
    assert_eq!(
        molds.cast_blade(&mut pool, "bronze", LaterShape::Mattock),
        Err(MoldError::Insufficient)
    );
    assert_eq!(pool.micro("bronze"), Part::Blade.cost_micro() / 2);
    assert_eq!(
        molds.cast_blade(&mut pool, "wood", LaterShape::Mattock),
        Err(MoldError::NotCastable)
    );
}

#[test]
fn shards_come_from_broken_parts_and_four_make_one_unit() {
    let mut bag = ShardBag::default();
    assert_eq!(bag.dismantle("steel", false), Err(ShardError::NotBroken));
    assert_eq!(bag.count("steel"), 0);
    for _ in 0..6 {
        bag.dismantle("steel", true).unwrap();
    }
    bag.dismantle("bronze", true).unwrap();
    let mut pool = Pool::new();
    // 6 个钢碎片：4 换 1 份，余 2；青铜只有 1 个，不够
    assert_eq!(bag.smelt(&mut pool, "steel"), 1);
    assert_eq!(bag.count("steel"), 2);
    assert_eq!(pool.micro("steel"), Part::Handle.cost_micro());
    assert_eq!(bag.smelt(&mut pool, "bronze"), 0);
    assert_eq!(bag.count("bronze"), 1);
    assert_eq!(SHARDS_PER_UNIT, 4);
    let e = entry("base:tool_shard");
    assert_eq!(e["tier"], 1);
    assert_eq!(e["fields"]["shards_per_unit"], 4);
    assert_eq!(e["fields"]["dismantle_forced"], false);
}

#[test]
fn pattern_chest_takes_only_patterns_and_molds_and_shows_missing() {
    let mut chest = PatternChest::default();
    assert!(chest.insert("base:pattern_mattock"));
    assert!(chest.insert("base:mold_mattock"));
    assert!(!chest.insert("base:blade_mattock_wood"));
    assert!(!chest.insert("base:tool_shard"));
    assert_eq!(chest_page("base:mold_cleaver"), Some("cleaver"));
    assert_eq!(chest_page("base:iron_ingot"), None);
    assert_eq!(
        chest.page("mattock"),
        vec!["base:mold_mattock", "base:pattern_mattock"]
    );
    assert!(chest.page("cleaver").is_empty());
    let expected: Vec<String> = LaterShape::ALL
        .into_iter()
        .flat_map(|s| [s.pattern_id(), s.mold_id()])
        .collect();
    assert_eq!(
        chest.missing(&expected),
        vec!["base:pattern_cleaver", "base:mold_cleaver"]
    );
    let e = entry("base:pattern_chest");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["tier"], 1);
}

#[test]
fn tooltip_lists_each_part_material_traits_and_total_durability() {
    let table = builtin().unwrap();
    let t = tool(LaterShape::Cleaver, "steel", "iron", "bronze");
    let (tips, durability) = tooltip(&t, &table).unwrap();
    assert_eq!(tips.len(), 3);
    assert_eq!(tips[0].part, Part::Blade);
    assert_eq!(tips[0].material, "steel");
    assert_eq!(tips[0].traits, vec!["tough".to_owned()]);
    assert!(tips[1].traits.is_empty(), "铁无特性");
    assert_eq!(tips[2].traits, vec!["conductive".to_owned()]);
    // 钢 800 × 铁握柄 115% + 青铜箍 50 = 920 + 50 = 970
    assert_eq!(durability, 970);
    assert!(tooltip(&tool(LaterShape::Cleaver, "nope", "iron", "iron"), &table).is_none());
    let e = entry("base:ui_tool_tooltip");
    assert_eq!(e["kind"], "data");
    assert!(e["fields"]["enemy_bonus"].is_null(), "敌人加成未给，不编");
}
