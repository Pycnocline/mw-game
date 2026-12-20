//! 压板机、粉碎机、车床、拉丝机、成型机的玩法验收；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_1::{Form, Run, Station};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content(rel: &str) -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../mw-content/data")
        .join(rel);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = content("shards/industry-materials-1/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 32);
    assert_eq!(have.difference(&want).count(), 0);
    assert_eq!(want.difference(&have).count(), 0);
}

#[test]
fn ids_round_trip_and_match_shard() {
    let shard = content("shards/industry-materials-1/shard.json");
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        let (s, t) = Station::parse(id).unwrap();
        assert_eq!(s.id(t).as_deref(), Some(id));
        assert_eq!(e["tier"].as_u64(), Some(u64::from(t)));
        assert_eq!(e["fields"]["station"].as_str(), Some(s.name()));
    }
    assert_eq!(Station::Press.id(1).as_deref(), Some("base:press"));
    assert_eq!(Station::Lathe.id(1).as_deref(), Some("base:lathe_t1"));
    assert_eq!(
        Station::Assembler.id(7).as_deref(),
        Some("base:assembler_t7")
    );
    assert_eq!(Station::Press.id(6), None);
    assert_eq!(Station::Assembler.id(8), None);
    assert_eq!(Station::Press.id(0), None);
    assert_eq!(Station::parse("base:assembler_t8"), None);
}

fn one(outputs: &[(Form, u32)], used: u32, left: u32) -> Run {
    Run {
        outputs: outputs.to_vec(),
        used,
        left,
    }
}

#[test]
fn press_turns_ingots_into_plates_one_to_one() {
    assert_eq!(
        Station::Press.run(Form::Ingot, 5, Form::Plate),
        Some(one(&[(Form::Plate, 5)], 5, 0))
    );
    assert_eq!(Station::Press.run(Form::Ingot, 0, Form::Plate), None);
    assert_eq!(Station::Press.run(Form::Rod, 1, Form::Plate), None);
}

#[test]
fn lathe_and_drawer_chain_is_lossless() {
    let rods = Station::Lathe.run(Form::Ingot, 3, Form::Rod).unwrap();
    assert_eq!(rods, one(&[(Form::Rod, 6)], 3, 0));
    let wires = Station::WireDrawer.run(Form::Rod, 6, Form::Wire).unwrap();
    assert_eq!(wires, one(&[(Form::Wire, 6)], 6, 0));
    // 3 锭 = 12 个四分之一份；6 线 = 6 * 2 = 12。
    assert_eq!(
        wires.outputs[0].1 * Form::Wire.quarters(),
        3 * Form::Ingot.quarters()
    );
}

#[test]
fn former_makes_gears_from_three_and_tubes_from_two() {
    assert_eq!(
        Station::Former.run(Form::Ingot, 7, Form::Gear),
        Some(one(&[(Form::Gear, 2)], 6, 1))
    );
    assert_eq!(
        Station::Former.run(Form::Ingot, 7, Form::Tube),
        Some(one(&[(Form::Tube, 3)], 6, 1))
    );
    assert_eq!(Station::Former.run(Form::Ingot, 2, Form::Gear), None);
    assert_eq!(Station::Former.run(Form::Ingot, 1, Form::Tube), None);
}

#[test]
fn crusher_splits_any_form_without_losing_share() {
    // 手算：2 杆 = 4 个四分之一份 = 1 粉；3 线 = 6 = 1 粉 + 2 碎粉；1 管 = 8 = 2 粉；1 齿轮 = 12 = 3 粉。
    assert_eq!(
        Station::Crusher.run(Form::Rod, 2, Form::Powder),
        Some(one(&[(Form::Powder, 1)], 2, 0))
    );
    assert_eq!(
        Station::Crusher.run(Form::Wire, 3, Form::Powder),
        Some(one(&[(Form::Powder, 1), (Form::Fines, 2)], 3, 0))
    );
    assert_eq!(
        Station::Crusher.run(Form::Tube, 1, Form::Powder),
        Some(one(&[(Form::Powder, 2)], 1, 0))
    );
    assert_eq!(
        Station::Crusher.run(Form::Gear, 1, Form::Powder),
        Some(one(&[(Form::Powder, 3)], 1, 0))
    );
    assert_eq!(
        Station::Crusher.run(Form::Rod, 1, Form::Powder),
        Some(one(&[(Form::Fines, 2)], 1, 0))
    );
    assert_eq!(Station::Crusher.run(Form::Powder, 4, Form::Powder), None);
    // 溢出时不产出：3 * (2^32 - 1) 超过 u32。
    assert_eq!(
        Station::Crusher.run(Form::Gear, u32::MAX, Form::Powder),
        None
    );
}

#[test]
fn assembler_has_no_numbers_yet() {
    for f in [Form::Ingot, Form::Plate, Form::Rod] {
        assert_eq!(Station::Assembler.run(f, 10, Form::Gear), None);
    }
}
