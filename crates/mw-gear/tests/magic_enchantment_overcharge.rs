//! 工具模块与超限玩法验收：读分片，驱动 `magic_enchantment_overcharge` 公开接口。
//! 期望值取自登记册说明列（上限 3 + 超限至多 2、合计 3、成本 16/32 等），手工推导。

use mw_gear::magic_enchantment_overcharge::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/magic-enchantment-overcharge/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let found = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    found.unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["magic-enchantment-overcharge"]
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
    assert_eq!(want.len(), 17);
}

#[test]
fn data_matches_register_text() {
    assert_eq!(
        entry("base:overcharge_table")["fields"]["max_over_levels"],
        2
    );
    for id in ["speed", "range", "save"] {
        let e = entry(&format!("base:module_{id}"));
        assert_eq!(e["fields"]["normal_cap"], 3);
        assert_eq!(e["fields"]["max_over_levels"], 2);
    }
    assert_eq!(entry("base:module_yield")["fields"]["normal_cap"], 2);
    assert_eq!(entry("base:overcharge_1")["fields"]["cost"]["rigid"], 16);
    assert_eq!(entry("base:overcharge_1")["fields"]["tool_over_total"], 3);
    assert_eq!(entry("base:overcharge_2")["fields"]["cost"]["heat"], 32);
    assert_eq!(entry("base:module_slot_armor")["fields"]["per_piece"], 2);
    assert_eq!(entry("base:module_mend")["fields"]["period_ms"], 30000);
    for id in ["smelt", "precise", "mend", "cushion", "gill", "pace"] {
        assert_eq!(entry(&format!("base:module_{id}"))["provisional"], true);
    }
    assert!(entry("base:module_yield").get("provisional").is_none());
}

#[test]
fn normal_cap_is_three_without_a_table() {
    let mut t = ToolModules::new();
    assert_eq!(t.set_level(Leveled::Speed, 3, false), Ok(()));
    assert_eq!(
        t.set_level(Leveled::Speed, 4, false),
        Err(LevelError::NeedsTable)
    );
    assert_eq!(t.level(Leveled::Speed), 3);
    assert_eq!(
        t.set_level(Leveled::Yield, 3, false),
        Err(LevelError::NeedsTable)
    );
}

#[test]
fn table_allows_two_extra_levels_per_module() {
    let mut t = ToolModules::new();
    assert_eq!(t.set_level(Leveled::Range, 5, true), Ok(()));
    assert_eq!(
        t.set_level(Leveled::Range, 6, true),
        Err(LevelError::OverModule)
    );
    assert_eq!(t.level(Leveled::Range), 5);
    assert_eq!(t.over_used(), 2);
}

#[test]
fn tool_over_total_is_three() {
    let mut t = ToolModules::new();
    t.set_level(Leveled::Speed, 5, true).unwrap();
    t.set_level(Leveled::Save, 4, true).unwrap();
    assert_eq!(t.over_used(), 3);
    assert_eq!(
        t.set_level(Leveled::Range, 4, true),
        Err(LevelError::OverTool)
    );
    // 把速度降到 4 级，腾出 1 级额度后范围可超 1 级
    t.set_level(Leveled::Speed, 4, true).unwrap();
    assert_eq!(t.set_level(Leveled::Range, 4, true), Ok(()));
    assert_eq!(t.over_used(), 3);
}

#[test]
fn overcharge_costs_and_refund() {
    assert_eq!(
        overcharge_cost(1),
        Some(Cost {
            rigid: 16,
            heat: 16
        })
    );
    assert_eq!(
        overcharge_cost(2),
        Some(Cost {
            rigid: 32,
            heat: 32
        })
    );
    assert_eq!(overcharge_cost(3), None);
    assert_eq!(
        overcharge_refund(2),
        Some(Cost {
            rigid: 16,
            heat: 16
        })
    );
    assert_eq!(overcharge_refund(1), None);
}

#[test]
fn yield_gives_one_extra_every_fourth_mining() {
    let mut y = YieldCounter::default();
    let extras: Vec<u32> = (0..12).map(|_| y.mine()).collect();
    assert_eq!(extras, vec![0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
}

#[test]
fn smelt_and_precise_cost_extra_wear() {
    assert_eq!(smelt_wear(1), 2);
    assert_eq!(precise_wear(1), 3);
    assert_eq!(precise_wear(5), 7);
}

#[test]
fn mend_repairs_one_per_thirty_seconds_for_one_rigid() {
    let mut m = Mend::default();
    let (mut wear, mut rigid) = (5, 3);
    assert_eq!(m.advance(29_999, true, &mut wear, &mut rigid), 0);
    assert_eq!(m.advance(1, true, &mut wear, &mut rigid), 1);
    assert_eq!((wear, rigid), (4, 2));
    assert_eq!(m.advance(60_000, true, &mut wear, &mut rigid), 2);
    assert_eq!((wear, rigid), (2, 0));
}

#[test]
fn mend_needs_rod_and_rigid_and_is_step_invariant() {
    let mut m = Mend::default();
    let (mut wear, mut rigid) = (3, 0);
    assert_eq!(m.advance(90_000, false, &mut wear, &mut rigid), 0);
    assert_eq!(m.advance(30_000, true, &mut wear, &mut rigid), 0, "没有刚");
    rigid = 1;
    assert_eq!(
        m.advance(1, true, &mut wear, &mut rigid),
        1,
        "有刚后立刻修复"
    );
    let mut a = Mend::default();
    let mut b = Mend::default();
    let (mut wa, mut ra, mut wb, mut rb) = (9, 9, 9, 9);
    let one = a.advance(300_000, true, &mut wa, &mut ra);
    let split: u32 = (0..300)
        .map(|_| b.advance(1000, true, &mut wb, &mut rb))
        .sum();
    assert_eq!((one, split), (9, 9), "耗尽 9 点磨损");
    assert_eq!((wa, ra), (wb, rb));
}

#[test]
fn armor_has_two_slots_and_piece_specific_modules() {
    let mut boots = ArmorPiece::new(Piece::Boots);
    assert_eq!(
        boots.install(ArmorModule::Gill),
        Err(ArmorError::WrongPiece)
    );
    assert_eq!(boots.fall_damage(7), 7);
    boots.install(ArmorModule::Cushion).unwrap();
    assert_eq!(boots.fall_damage(7), 0);
    boots.install(ArmorModule::Cushion).unwrap();
    assert_eq!(boots.install(ArmorModule::Cushion), Err(ArmorError::Full));
}

#[test]
fn gill_triples_breath_and_pace_adds_ten_percent() {
    let mut helmet = ArmorPiece::new(Piece::Helmet);
    assert_eq!(helmet.breath_ms(15_000), 15_000);
    helmet.install(ArmorModule::Gill).unwrap();
    assert_eq!(helmet.breath_ms(15_000), 45_000);
    let mut legs = ArmorPiece::new(Piece::Leggings);
    legs.install(ArmorModule::Pace).unwrap();
    assert_eq!(legs.walk_speed(1000), 1100);
    assert_eq!(ArmorPiece::new(Piece::Leggings).walk_speed(1000), 1000);
}
