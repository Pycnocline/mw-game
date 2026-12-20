//! Group `industry-materials-8`: shard coverage and the rules of materials,
//! components and hand tools. Expected values are written out from the design
//! table, not read back from the module.

use mw_machine::industry_materials_8::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-materials-8";

fn shard() -> Value {
    let path = format!(
        "{}/../mw-content/data/shards/{GROUP}/shard.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}

#[test]
fn shard_ids_equal_plan() {
    let plan_path = format!(
        "{}/../mw-content/data/shard-plan.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(plan_path).unwrap()).unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let s = shard();
    assert_eq!(s["group"], GROUP);
    let list: Vec<String> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len(), "duplicate ids");
    assert_eq!(have, want);
    assert_eq!(want.len(), 65);
}

#[test]
fn molten_portion_is_120_ml() {
    assert_eq!(portions_to_ml(1), 120);
    assert_eq!(portions_to_ml(9), 1080);
    assert_eq!(ml_to_portions(500), (4, 20));
    assert_eq!(ml_to_portions(119), (0, 119));
    assert_eq!(entry("base:molten_copper")["fields"]["portion_ml"], 120);
}

#[test]
fn material_table_matches_design_and_shard() {
    // (key, process tier, hardness, conductive)
    let design = [
        ("copper", 0, 2, true),
        ("tin", 0, 1, true),
        ("lead", 0, 1, false),
        ("zinc", 1, 3, false),
        ("bronze", 1, 4, false),
        ("iron", 1, 5, false),
        ("gold", 1, 2, true),
        ("silver", 1, 2, true),
        ("nickel", 2, 4, false),
        ("steel", 2, 6, false),
    ];
    assert_eq!(MATERIALS.len(), design.len());
    for (key, tier, hard, cond) in design {
        let spec = material(key).unwrap();
        assert_eq!(
            (spec.process_tier, spec.hardness, spec.conductive),
            (tier, hard, cond),
            "{key}"
        );
        let e = entry(&format!("material:{key}"));
        assert_eq!(e["tier"], tier, "{key}");
        assert_eq!(e["fields"]["hardness"], hard, "{key}");
        assert_eq!(e["fields"]["conductive"], cond, "{key}");
    }
    let alloys: Vec<_> = MATERIALS
        .iter()
        .filter(|s| s.alloy)
        .map(|s| s.key)
        .collect();
    assert_eq!(alloys, ["bronze", "steel"]);
    assert!(material("quartz").is_none());
}

#[test]
fn casing_sets_supply_cap() {
    assert_eq!(casing_supply_cap(1), 1);
    assert_eq!(casing_supply_cap(4), 4);
    assert_eq!(casing_supply_cap(7), 7);
    assert_eq!(casing_supply_cap(9), 7);
    assert_eq!(entry("base:casing_t5")["fields"]["supply_cap"], 5);
}

#[test]
fn control_board_adds_up_to_two_stations() {
    assert_eq!(extra_stations(3, 3), 0);
    assert_eq!(extra_stations(2, 3), 0);
    assert_eq!(extra_stations(4, 3), 1);
    assert_eq!(extra_stations(5, 3), 2);
    assert_eq!(extra_stations(7, 3), 2);
    assert_eq!(entry("base:control_board_t1")["fields"]["max_extra"], 2);
}

#[test]
fn drive_unlocks_overclock_one_tier_up() {
    assert!(!overclock_unlocked(3, 3));
    assert!(!overclock_unlocked(2, 3));
    assert!(overclock_unlocked(4, 3));
    assert!(overclock_unlocked(7, 1));
    assert_eq!(forming_tier(3), 3);
    assert_eq!(forming_tier(7), 7);
}

#[test]
fn hammer_turns_three_ingots_into_two_plates() {
    assert_eq!(hammer_plates(2).made, 0);
    let c = hammer_plates(3);
    assert_eq!((c.batches, c.made, c.ingots_left), (1, 2, 0));
    let c = hammer_plates(10);
    assert_eq!((c.batches, c.made, c.ingots_left), (3, 6, 1));
    let r = &entry("base:hammer")["fields"]["recipes"][0];
    assert_eq!(
        (&r["inputs"][0][1], &r["outputs"][0][1]),
        (&3.into(), &2.into())
    );
}

#[test]
fn file_turns_one_ingot_into_one_rod() {
    let c = file_rods(5);
    assert_eq!((c.made, c.ingots_left), (5, 0));
    assert_eq!(file_rods(0).made, 0);
}
