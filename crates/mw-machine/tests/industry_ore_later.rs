//! Group `industry-ore-later`: shard coverage, the centrifuge and the grinding
//! ball. Expected values come from the issue's table (one ball per 40 batches,
//! one plate to four balls), not from the module.

use mw_machine::industry_ore_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-ore-later";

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
    assert_eq!(want.len(), 8);
}

#[test]
fn metals_and_ores_match_the_table() {
    let al = entry("material:aluminum");
    assert_eq!(
        (
            &al["tier"],
            &al["fields"]["hardness"],
            &al["fields"]["conductive"]
        ),
        (&2.into(), &3.into(), &true.into())
    );
    let ti = entry("material:titanium");
    assert_eq!(
        (
            &ti["tier"],
            &ti["fields"]["hardness"],
            &ti["fields"]["conductive"]
        ),
        (&4.into(), &7.into(), &false.into())
    );
    for id in ["base:ore_bauxite", "base:ore_chromium"] {
        let o = entry(id);
        assert_eq!(o["kind"], "block");
        assert_eq!(o["fields"]["class"], "resource");
        assert_eq!(o["fields"]["new"], true);
    }
}

#[test]
fn centrifuge_comes_in_tiers_two_to_four() {
    assert_eq!(centrifuge_id(1), None);
    assert_eq!(centrifuge_id(5), None);
    for t in 2..=4u8 {
        let id = centrifuge_id(t).unwrap();
        assert_eq!(id, format!("base:centrifuge_t{t}"));
        assert_eq!(entry(&id)["tier"], t);
        assert_eq!(entry(&id)["fields"]["conserves_micro_shares"], true);
    }
}

#[test]
fn centrifuge_gives_back_every_micro_share() {
    // 3 parts powder, 2 parts liquid per batch (5 per batch); 23 in the tank.
    let s = separate(23, &[("powder", 3), ("liquid", 2)]).unwrap();
    assert_eq!(s.batches, 4);
    assert_eq!(
        s.parts,
        [("powder".to_owned(), 12), ("liquid".to_owned(), 8)]
    );
    assert_eq!(s.left, 3);
    let back: u64 = s.parts.iter().map(|p| p.1).sum();
    assert_eq!(back + s.left, 23);
    // Under one batch nothing is separated and nothing is lost.
    let none = separate(4, &[("powder", 3), ("liquid", 2)]).unwrap();
    assert_eq!((none.batches, none.left), (0, 4));
    assert!(separate(10, &[("a", 1)]).is_none());
    assert!(separate(10, &[("a", 1), ("b", 0)]).is_none());
}

#[test]
fn a_ball_lasts_forty_fine_batches() {
    let mut c = BallCharge::default();
    let mut balls = 2u64;
    for _ in 0..40 {
        c.run_batch(Stage::Fine, &mut balls).unwrap();
    }
    assert_eq!((balls, c.consumed(), c.left()), (1, 1, 0));
    // The 41st batch opens a new window and takes the second ball.
    c.run_batch(Stage::Fine, &mut balls).unwrap();
    assert_eq!((balls, c.consumed(), c.left()), (0, 2, 39));
    for _ in 0..39 {
        c.run_batch(Stage::Fine, &mut balls).unwrap();
    }
    assert_eq!((balls, c.consumed()), (0, 2));
    assert_eq!(
        entry("base:grinding_ball")["fields"]["batches_per_unit"],
        40
    );
}

#[test]
fn no_ball_stops_fine_grinding_only() {
    let mut c = BallCharge::default();
    let mut balls = 0u64;
    assert_eq!(c.run_batch(Stage::Fine, &mut balls), Err(NoBall));
    assert_eq!((c.consumed(), c.left()), (0, 0));
    // Coarse grinding goes on without a ball and uses none.
    for _ in 0..100 {
        c.run_batch(Stage::Coarse, &mut balls).unwrap();
    }
    assert_eq!((balls, c.consumed()), (0, 0));
    // A ball arrives and fine grinding resumes.
    balls = 1;
    c.run_batch(Stage::Fine, &mut balls).unwrap();
    assert_eq!((balls, c.consumed(), c.left()), (0, 1, 39));
}

#[test]
fn one_plate_presses_into_four_balls_provisionally() {
    assert_eq!(balls_from_plates(1), 4);
    assert_eq!(balls_from_plates(5), 20);
    let b = entry("base:grinding_ball");
    assert_eq!(b["provisional"], true);
    assert_eq!(b["fields"]["material"], "material:steel");
    assert_eq!(b["fields"]["missing_stops"], "fine_grinding_only");
    let r = &b["fields"]["recipes"][0];
    assert_eq!(r["inputs"][0]["n"], 1);
    assert_eq!(
        r["outputs"][0],
        serde_json::json!(["base:grinding_ball", 4])
    );
}
