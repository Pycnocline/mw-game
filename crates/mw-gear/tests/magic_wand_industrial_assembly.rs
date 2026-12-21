//! 谐导棒组玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_gear::magic_wand_industrial_assembly::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-wand-industrial-assembly";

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
    assert_eq!(want.len(), 19);
}

#[test]
fn wand_capacities_are_50_150_400_per_base() {
    for (w, cap) in WANDS.iter().zip([50u32, 150, 400]) {
        assert_eq!(w.capacity, cap);
        assert_eq!(entry(w.id)["fields"]["capacity_each_base"], cap);
        assert_eq!(entry(w.cap_id)["fields"]["capacity_each_base"], cap);
        let mut wand = Wand::assemble(w.tier, SHAFTS[0]).unwrap();
        for base in 0..BASES.len() {
            assert_eq!(wand.fill(base, 10_000), cap);
            assert_eq!(wand.amount(base), cap);
            assert_eq!(wand.fill(base, 1), 0);
        }
    }
    assert_eq!(BASES.len(), 4);
}

#[test]
fn cap_needs_plate_and_matching_board() {
    assert_eq!(assemble_cap(2, 2), Ok(2));
    assert_eq!(assemble_cap(2, 3), Err(GearError::TierMismatch));
    assert_eq!(assemble_cap(4, 4), Err(GearError::TierMismatch));
    assert_eq!(
        entry("base:wand_cap_t2")["fields"]["board_tier_equal"],
        true
    );
}

#[test]
fn shaft_changes_nothing_but_look() {
    for s in SHAFTS {
        assert_eq!(entry(s)["fields"]["affects"][0], "appearance");
        let w = Wand::assemble(3, s).unwrap();
        assert_eq!((w.capacity(), w.shaft()), (400, s));
    }
    assert_eq!(
        Wand::assemble(1, "base:wand_shaft_wood"),
        Err(GearError::UnknownShaft)
    );
    assert_eq!(Wand::assemble(0, SHAFTS[0]), Err(GearError::TierMismatch));
    assert_eq!(SHAFTS.len(), 5);
}

#[test]
fn charger_gives_ten_per_second() {
    assert_eq!(
        entry("base:essence_charger")["fields"]["charge_per_s"],
        CHARGE_PER_S
    );
    assert_eq!(charged_in(1_000), 10);
    assert_eq!(charged_in(2_500), 25);
    assert_eq!(charged_in(99), 0);
    // 补满二级棒的一种基谐 150 要 15 秒；补 1 单位向上取整 100 毫秒。
    assert_eq!(time_to_charge_ms(150), 15_000);
    assert_eq!(time_to_charge_ms(1), 100);
    let mut w = Wand::assemble(1, SHAFTS[1]).unwrap();
    assert_eq!(w.fill(FLOW, charged_in(7_000)), 50);
    assert_eq!(w.amount(FLOW), 50);
}

#[test]
fn focus_slot_holds_one_focus() {
    let mut w = Wand::assemble(2, SHAFTS[2]).unwrap();
    assert_eq!(entry("base:wand_focus_slot")["fields"]["per_wand"], 1);
    assert!(entry("base:wand_focus_slot")["provisional"]
        .as_bool()
        .unwrap());
    assert_eq!(w.use_focus(), Err(GearError::NoFocus));
    w.equip(Focus::Grow).unwrap();
    assert_eq!(w.equip(Focus::Mend), Err(GearError::SlotTaken));
    assert_eq!(w.unequip(), Some(Focus::Grow));
    w.equip(Focus::Mend).unwrap();
}

#[test]
fn focus_actions_cost_wand_stock() {
    let mut w = Wand::assemble(2, SHAFTS[3]).unwrap();
    w.fill(RIGID, 5);
    w.fill(FLOW, 5);
    // 修补：刚 5 → 3，修复 10。
    w.equip(Focus::Mend).unwrap();
    assert_eq!(w.use_focus(), Ok(Effect::Repair(10)));
    assert_eq!((w.amount(RIGID), w.amount(FLOW)), (3, 5));
    assert_eq!(w.use_focus(), Ok(Effect::Repair(10)));
    assert_eq!(w.use_focus(), Err(GearError::Short(1)));
    assert_eq!(w.amount(RIGID), 1);
    // 催长：流 5 → 1，推进 1 阶段；再用缺 3。
    w.unequip();
    w.equip(Focus::Grow).unwrap();
    assert_eq!(w.use_focus(), Ok(Effect::Growth(1)));
    assert_eq!(w.amount(FLOW), 1);
    assert_eq!(w.use_focus(), Err(GearError::Short(3)));
    // 搬运：流 1 → 0，半径 4。
    w.unequip();
    w.equip(Focus::Gather).unwrap();
    assert_eq!(w.use_focus(), Ok(Effect::Gather(4)));
    assert_eq!(w.amount(FLOW), 0);
    for (f, id, base, cost) in [
        (Focus::Mend, "base:wand_focus_mend", "rigid", 2),
        (Focus::Grow, "base:wand_focus_grow", "flow", 4),
        (Focus::Gather, "base:wand_focus_gather", "flow", 1),
    ] {
        assert_eq!(f.id(), id);
        assert_eq!(entry(id)["fields"]["cost_base"], base);
        assert_eq!(entry(id)["fields"]["cost"], cost);
        assert_eq!(
            f.cost(),
            (BASES.iter().position(|b| *b == base).unwrap(), cost)
        );
        assert!(entry(id)["provisional"].as_bool().unwrap());
    }
}

#[test]
fn research_unlocks_slot_and_three_foci() {
    let e = entry(RESEARCH);
    assert_eq!(e["fields"]["unlocks"].as_array().unwrap().len(), 4);
    assert_eq!(entry("base:wand_focus_blank")["tier"], 2);
}
