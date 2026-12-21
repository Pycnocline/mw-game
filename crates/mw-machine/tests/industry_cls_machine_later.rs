//! Group `industry-cls-machine-later`: shard coverage, alloyer, melter, caster,
//! electrolyzer, recycler, pumps. Expected values are worked out from the
//! quarter-share table (powder, ingot, plate 4; rod 2; fines 1; gear 12; pipe 8).

use mw_machine::industry_cls_machine_later::*;
use mw_machine::industry_materials_1::Form;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-cls-machine-later";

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

fn stock(items: &[(&str, u64)]) -> Vec<(String, u64)> {
    items.iter().map(|i| (i.0.to_owned(), i.1)).collect()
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
    assert_eq!(want.len(), 28);
}

#[test]
fn tier_ranges_match_the_table() {
    // alloyer t1-t5, melter/caster/recycler t2-t5, electrolyzer/water pump t1-t4, pump rig t1-t3
    let table = [
        (ClsMachine::Alloyer, "alloyer", 1, 5),
        (ClsMachine::Melter, "melter", 2, 5),
        (ClsMachine::Caster, "caster", 2, 5),
        (ClsMachine::Electrolyzer, "electrolyzer", 1, 4),
        (ClsMachine::Recycler, "recycler", 2, 5),
        (ClsMachine::PumpRig, "pump_rig", 1, 3),
        (ClsMachine::WaterPump, "water_pump", 1, 4),
    ];
    let mut total = 0;
    for (m, name, lo, hi) in table {
        assert_eq!(m.block_id(lo - 1), None, "{name}");
        assert_eq!(m.block_id(hi + 1), None, "{name}");
        for t in lo..=hi {
            let id = m.block_id(t).unwrap();
            assert_eq!(id, format!("base:{name}_t{t}"));
            assert_eq!(entry(&id)["tier"], t);
            total += 1;
        }
    }
    assert_eq!(total, 28);
    assert_eq!(ClsMachine::ALL.len(), 7);
}

#[test]
fn alloyer_is_lossless_for_two_and_three_parts() {
    // 2 parts: ratio 3:1 quarters; 13 + 5 in stock gives 4 batches (13/3 = 4, 5/1 = 5).
    let mut s = stock(&[("gold", 13), ("silver", 5)]);
    let (batches, made) = alloy(&mut s, &[("gold", 3), ("silver", 1)]).unwrap();
    assert_eq!((batches, made), (4, 16));
    assert_eq!(s, stock(&[("gold", 1), ("silver", 1)]));
    // Input taken equals alloy made: (13 + 5) - (1 + 1) = 16.
    assert_eq!(13 + 5 - 2, made);
    // 3 parts: 2:1:1 from 8, 4, 4 gives 4 batches of 4 quarters.
    let mut t = stock(&[("a", 8), ("b", 4), ("c", 4)]);
    assert_eq!(
        alloy(&mut t, &[("a", 2), ("b", 1), ("c", 1)]),
        Some((4, 16))
    );
    assert_eq!(t, stock(&[("a", 0), ("b", 0), ("c", 0)]));
}

#[test]
fn alloyer_refuses_bad_ratios_and_short_stock_without_change() {
    let mut s = stock(&[("a", 9), ("b", 1)]);
    assert_eq!(alloy(&mut s, &[("a", 3)]), None);
    assert_eq!(alloy(&mut s, &[("a", 1), ("a", 1)]), None);
    assert_eq!(alloy(&mut s, &[("a", 1), ("b", 0)]), None);
    assert_eq!(
        alloy(&mut s, &[("a", 1), ("b", 1), ("c", 1), ("d", 1)]),
        None
    );
    // b is short for one batch of 2.
    assert_eq!(alloy(&mut s, &[("a", 3), ("b", 2)]), None);
    assert_eq!(s, stock(&[("a", 9), ("b", 1)]));
}

#[test]
fn melter_keeps_the_amount_and_caster_gives_it_back() {
    // 5 ingots = 20 quarters of molten; 2 gears = 24; 3 fines = 3.
    assert_eq!(melt(Form::Ingot, 5), 20);
    assert_eq!(melt(Form::Gear, 2), 24);
    assert_eq!(melt(Form::Fines, 3), 3);
    // 20 quarters cast to 5 ingots, 5 plates, 10 rods, 2 pipes + 4 left, 1 gear + 8 left.
    assert_eq!(cast(20, Form::Ingot), Some((5, 0)));
    assert_eq!(cast(20, Form::Plate), Some((5, 0)));
    assert_eq!(cast(20, Form::Rod), Some((10, 0)));
    assert_eq!(cast(20, Form::Tube), Some((2, 4)));
    assert_eq!(cast(20, Form::Gear), Some((1, 8)));
    // Round trip: melt a gear, cast a gear.
    assert_eq!(cast(melt(Form::Gear, 1), Form::Gear), Some((1, 0)));
}

#[test]
fn caster_only_takes_five_forms() {
    for f in [Form::Ingot, Form::Plate, Form::Rod, Form::Gear, Form::Tube] {
        assert!(castable(f));
    }
    for f in [Form::Wire, Form::Powder, Form::Fines] {
        assert!(!castable(f));
        assert_eq!(cast(100, f), None);
    }
}

#[test]
fn electrolyzer_runs_on_a_declared_split_and_stops_on_a_full_port() {
    // Declared by the caller: 90 ml water gives 60 ml hydrogen and 30 ml oxygen.
    let split = Split {
        water_ml: 90,
        hydrogen_ml: 60,
        oxygen_ml: 30,
    };
    // Water for 10 batches, hydrogen room for 4, oxygen room for 20: runs 4.
    assert_eq!(electrolyze(split, 900, 240, 600, 100), 4);
    // Oxygen port with room for 2 whole batches (65 / 30).
    assert_eq!(electrolyze(split, 900, 600, 65, 100), 2);
    // Not enough water for one batch.
    assert_eq!(electrolyze(split, 89, 600, 600, 100), 0);
    assert_eq!(electrolyze(split, 900, 600, 600, 3), 3);
}

#[test]
fn recycler_returns_recipe_shares_minus_the_declared_loss() {
    let part = [
        Piece {
            material: "iron".into(),
            quarters: 18,
            loss: 3,
        },
        Piece {
            material: "copper".into(),
            quarters: 8,
            loss: 0,
        },
    ];
    let r = recycle(&part).unwrap();
    // iron: 18 - 3 = 15 quarters = 3 powder + 3 fines; copper: 8 = 2 powder.
    assert_eq!((r[0].powder, r[0].fines, r[0].lost), (3, 3, 3));
    assert_eq!((r[1].powder, r[1].fines, r[1].lost), (2, 0, 0));
    // Nothing disappears: returned plus lost equals the recipe.
    let total: u64 = r.iter().map(|x| x.powder * 4 + x.fines + x.lost).sum();
    assert_eq!(total, 18 + 8);
    // A loss above the recipe is refused.
    let bad = [Piece {
        material: "iron".into(),
        quarters: 2,
        loss: 3,
    }];
    assert_eq!(recycle(&bad), None);
}

#[test]
fn pump_rig_walks_its_sequence_only_on_the_field() {
    let seq = [30u64, 10, 20];
    let mut c = PumpCursor::default();
    assert_eq!(c.pull(false, &seq), 0);
    let got: Vec<u64> = (0..7).map(|_| c.pull(true, &seq)).collect();
    assert_eq!(got, [30, 10, 20, 30, 10, 20, 30]);
    // Off the field the cursor does not move.
    assert_eq!(c.pull(false, &seq), 0);
    assert_eq!(c.pull(true, &seq), 10);
    assert_eq!(PumpCursor::default().pull(true, &[]), 0);
    let e = entry("base:pump_rig_t2");
    assert_eq!(e["fields"]["requires_block"], "oil_field");
    assert_eq!(e["fields"]["rate_levels"], 3);
}

#[test]
fn water_pump_needs_a_source_and_fits_the_tank() {
    assert_eq!(pump_water(true, 250, 1_000), 250);
    assert_eq!(pump_water(true, 250, 100), 100);
    assert_eq!(pump_water(false, 250, 1_000), 0);
    assert_eq!(
        entry("base:water_pump_t1")["fields"]["no_source_no_work"],
        true
    );
}
