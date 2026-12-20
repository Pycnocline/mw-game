//! Group `industry-chemistry`: shard coverage, tower layers, residue, catalyst
//! bed and hydrogen. Expected values come from the design table, not the module.

use mw_machine::industry_chemistry::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-chemistry";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}

#[test]
fn shard_ids_equal_plan() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    assert_eq!(want.len(), 23);
}

#[test]
fn layers_add_one_fraction_each_up_to_five() {
    // Design table: layer 1..5 collect 100, 300, 250, 250, 100.
    let table = [100u64, 300, 250, 250, 100];
    for k in 1..=5u8 {
        let d = distill(k, 1).unwrap();
        let got: Vec<u64> = d.fractions.iter().map(|f| f.1).collect();
        assert_eq!(got, table[..k as usize], "k={k}");
        assert_eq!(d.fractions.last().unwrap().0.layer(), k);
    }
    assert_eq!(distill(0, 1), Err(TowerError::BadLayers(0)));
    assert_eq!(distill(6, 1), Err(TowerError::BadLayers(6)));
    let layers = &entry("base:tower_layer")["fields"];
    assert_eq!(layers["max_layers"], 5);
    for (i, f) in Fraction::ALL.iter().enumerate() {
        assert_eq!(layers["layers"][i]["fluid"], f.id());
        assert_eq!(layers["layers"][i]["ml"], table[i]);
        assert_eq!(entry(f.id())["fields"]["layer"], i + 1);
    }
}

#[test]
fn runs_scale_and_residue_keeps_the_rest() {
    let d = distill(2, 3).unwrap();
    let sum: u64 = d.fractions.iter().map(|f| f.1).sum();
    assert_eq!(sum, 3 * (100 + 300));
    let r = d.residue.unwrap();
    assert_eq!((r.k, r.runs), (2, 3));
    assert_eq!(r.id(), "base:residue_oil_k2");
    assert_eq!(
        r.contents().iter().map(|c| c.1).collect::<Vec<_>>(),
        [750, 750, 300]
    );
    assert!(distill(5, 1).unwrap().residue.is_none());
    assert_eq!(residue_id(5), None);
    for k in 1..=4u8 {
        let id = residue_id(k).unwrap();
        assert_eq!(entry(&id)["tier"], k);
    }
}

#[test]
fn residue_goes_only_to_a_taller_tower_and_loses_nothing() {
    let r = distill(2, 2).unwrap().residue.unwrap();
    for tower in [1u8, 2] {
        assert_eq!(
            r.separate(tower),
            Err(TowerError::NeedsTallerTower {
                residue_k: 2,
                tower
            })
        );
    }
    let d = r.separate(4).unwrap();
    assert_eq!(
        d.fractions.iter().map(|f| f.1).collect::<Vec<_>>(),
        [500, 500]
    );
    let again = d.residue.unwrap();
    assert_eq!((again.k, again.id().as_str()), (4, "base:residue_oil_k4"));
    // Two towers in sequence collect what one five-layer tower does.
    let rest = again.separate(5).unwrap();
    assert!(rest.residue.is_none());
    assert_eq!(rest.fractions[0], (Fraction::Bitumen, 200));
}

#[test]
fn light_gas_burns_only_when_allowed() {
    let kept = dispose_light_gas(100, 60, false);
    assert_eq!((kept.stored, kept.burned, kept.held_back), (60, 0, 40));
    let burned = dispose_light_gas(100, 60, true);
    assert_eq!(
        (burned.stored, burned.burned, burned.held_back),
        (60, 40, 0)
    );
    let fits = dispose_light_gas(100, 500, true);
    assert_eq!((fits.stored, fits.burned, fits.held_back), (100, 0, 0));
    let f = entry("base:light_gas");
    assert_eq!(f["fields"]["burned_is_own_loss_line"], true);
}

#[test]
fn catalyst_is_taken_once_per_fifty_batches() {
    let mut bed = CatalystBed::default();
    let mut supply = 3u64;
    for _ in 0..50 {
        bed.run_batch(&mut supply).unwrap();
    }
    assert_eq!((supply, bed.consumed()), (2, 1));
    assert_eq!(bed.left(), 0);
    bed.run_batch(&mut supply).unwrap();
    assert_eq!((supply, bed.consumed(), bed.left()), (1, 2, 49));
    for _ in 0..49 {
        bed.run_batch(&mut supply).unwrap();
    }
    assert_eq!((supply, bed.consumed()), (1, 2));
    assert_eq!(
        entry("base:catalyst_bed")["fields"]["batches_per_catalyst"],
        50
    );
    assert_eq!(entry("base:catalyst")["fields"]["batches_per_unit"], 50);
}

#[test]
fn empty_supply_stops_the_next_window_only() {
    let mut bed = CatalystBed::default();
    let mut supply = 1u64;
    for _ in 0..50 {
        bed.run_batch(&mut supply).unwrap();
    }
    assert_eq!(bed.run_batch(&mut supply), Err(Short::Catalyst));
    assert_eq!((supply, bed.consumed(), bed.left()), (0, 1, 0));
}

#[test]
fn cracking_takes_hydrogen_and_a_catalyst_together() {
    let h = entry("base:hydrogen");
    assert_eq!(
        (&h["fields"]["ml_light"], &h["fields"]["ml_heavy"]),
        (&20.into(), &40.into())
    );
    assert!(ChemController::new(1).is_none() && ChemController::new(7).is_none());
    let mut c = ChemController::new(4).unwrap();
    assert_eq!(c.block_id(), "base:chem_controller_t4");
    c.mode = ChemMode::CrackHeavy;
    let (mut hydrogen, mut catalyst) = (100u64, 1u64);
    c.start_batch(&mut hydrogen, &mut catalyst).unwrap();
    assert_eq!((hydrogen, catalyst), (60, 0));
    c.mode = ChemMode::CrackLight;
    c.start_batch(&mut hydrogen, &mut catalyst).unwrap();
    assert_eq!((hydrogen, catalyst), (40, 0));
    // Short hydrogen leaves the bed untouched.
    let mut fresh = ChemController::new(2).unwrap();
    fresh.mode = ChemMode::CrackHeavy;
    let (mut h2, mut c2) = (39u64, 5u64);
    assert_eq!(
        fresh.start_batch(&mut h2, &mut c2),
        Err(Short::Hydrogen { need: 40, have: 39 })
    );
    assert_eq!((h2, c2, fresh.bed.consumed()), (39, 5, 0));
}
