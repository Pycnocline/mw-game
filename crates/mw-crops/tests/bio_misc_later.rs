//! 农业后期零散条目验收：读分片，驱动 `bio_misc_later`。期望值取自登记册说明列，手工推导。

use mw_crops::bio_misc_later::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

fn entries() -> Vec<Value> {
    let v = read("shards/bio-misc-later/shard.json");
    assert_eq!(v["group"], "bio-misc-later");
    v["entries"].as_array().unwrap().clone()
}

fn fields(id: &str) -> Value {
    let e = entries().into_iter().find(|e| e["id"] == id);
    e.unwrap()["fields"].clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let have: BTreeSet<String> = entries()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["bio-misc-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(have.len(), 16);
}

#[test]
fn tree_slots_hold_one_species_up_to_sixteen_and_keep_saplings() {
    let mut t = TreeSlot::new(TreeSlotKind::Timber);
    assert!(t.harvest().is_empty());
    assert_eq!(t.plant("base:sapling", false, 10), Ok(()));
    assert_eq!(
        t.plant("base:sapling_palm", false, 1),
        Err(PlantError::Mixed)
    );
    assert_eq!(t.plant("base:sapling", false, 7), Err(PlantError::Full));
    assert_eq!(t.plant("base:sapling", false, 6), Ok(()));
    assert_eq!(t.harvest(), [TreeYield::Log, TreeYield::Sapling]);
    assert_eq!((t.plants(), t.species()), (16, Some("base:sapling")));

    let mut o = TreeSlot::new(TreeSlotKind::Orchard);
    assert_eq!(o.plant("base:sapling", false, 1), Err(PlantError::NotFruit));
    assert_eq!(o.plant("base:sapling_fruit", true, 16), Ok(()));
    assert_eq!(o.harvest(), [TreeYield::Fruit, TreeYield::Sapling]);
    for id in ["timber", "orchard"] {
        let f = fields(&format!("base:greenhouse_slot_{id}_t4"));
        assert_eq!(f["max_plants"], TREE_SLOT_PLANTS);
    }
}

#[test]
fn swine_and_fluids_follow_the_catalog_numbers() {
    let cull: Vec<Value> = swine_cull(true).iter().map(|c| json!([c.0, c.1])).collect();
    assert_eq!(fields("base:animal_swine")["cull"], Value::Array(cull));
    assert!(swine_cull(false).is_empty());
    assert_eq!(protein_for_biomass(2), 1);
    assert_eq!(protein_for_biomass(3), 2);
    assert_eq!(fertilizer_from_fluid(5), 5);
    assert_eq!(fields("base:fluid_protein")["biomass_amount_pct"], 50);
    assert_eq!(
        fields("base:wild_herd_swine")["becomes"],
        "base:animal_swine"
    );
}

#[test]
fn cookware_steps_and_ice() {
    assert_eq!(churn("base:milk"), Some("base:cream"));
    assert_eq!(churn("base:cream"), Some("base:butter"));
    assert_eq!(churn("base:butter"), None);
    assert_eq!(icebox_use(3, 2), Some(1));
    assert_eq!(icebox_use(0, 1), None);
    assert_eq!(fields("base:cookware_quern")["consumed"], false);
}

#[test]
fn strains_match_shard_and_are_not_consumed() {
    for id in ["cellulose", "fixer", "acetic", "lactic"] {
        let id = format!("base:strain_{id}");
        let f = fields(&id);
        assert_eq!(f["consumed"], false);
        let input = f["inputs_any"][0]
            .as_str()
            .or(f["inputs"][0].as_str())
            .unwrap();
        let (out, side) = strain_output(&id, input).unwrap();
        assert_eq!(f["output"], out);
        assert_eq!(f["byproduct"].as_str(), side);
        assert_eq!(strain_output(&id, "base:water"), None);
    }
}
