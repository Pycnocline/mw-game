//! Group `industry-chemistry-later`: shard coverage, declared-ratio blends,
//! the air separator's stop and the still. Expected values come from the design
//! table in the issue, not from the module.

use mw_machine::industry_chemistry_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-chemistry-later";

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
    assert_eq!(want.len(), 12);
}

#[test]
fn materials_match_the_table() {
    // (id, tier, hardness, conductive)
    for (id, tier, hard) in [
        ("material:stainless", 3, 7),
        ("material:sulfur", 0, 1),
        ("material:rubber", 1, 1),
    ] {
        let e = entry(id);
        assert_eq!(e["tier"], tier, "{id}");
        assert_eq!(e["fields"]["hardness"], hard, "{id}");
        assert_eq!(e["fields"]["conductive"], false, "{id}");
    }
    assert_eq!(entry("material:stainless")["fields"]["alloy"], true);
    assert_eq!(entry("material:rubber")["fields"]["class"], "polymer");
    assert_eq!(entry("material:sulfur")["fields"]["class"], "mineral");
}

#[test]
fn machines_exist_at_tiers_two_to_four_only() {
    for m in [ChemMachine::Mixer, ChemMachine::AirSeparator] {
        assert_eq!(m.block_id(1), None);
        assert_eq!(m.block_id(5), None);
    }
    for t in 2..=4u8 {
        let mixer = ChemMachine::Mixer.block_id(t).unwrap();
        assert_eq!(mixer, format!("base:mixer_t{t}"));
        assert_eq!(entry(&mixer)["tier"], t);
        let air = ChemMachine::AirSeparator.block_id(t).unwrap();
        assert_eq!(air, format!("base:air_separator_t{t}"));
        assert_eq!(entry(&air)["tier"], t);
    }
}

#[test]
fn mixer_blends_by_ratio_and_loses_nothing() {
    // Declared 3 parts powder A to 1 part liquid B per batch.
    let blend = Blend::new(&[("a", 3), ("b", 1)]).unwrap();
    assert_eq!(blend.batch_total(), 4);
    let mut s = stock(&[("a", 10), ("b", 5)]);
    let mix = blend.mix(&mut s, u64::MAX).unwrap();
    // 10 / 3 = 3 batches, limited by A.
    assert_eq!(mix.batches, 3);
    assert_eq!(s, stock(&[("a", 1), ("b", 2)]));
    assert_eq!(mix.total(), 12);
    // Taken from stock equals what the mixture holds.
    assert_eq!(10 + 5 - (1 + 2), mix.total());
    // A cap on batches is respected.
    let mut s2 = stock(&[("a", 30), ("b", 10)]);
    assert_eq!(blend.mix(&mut s2, 2).unwrap().batches, 2);
    assert_eq!(s2, stock(&[("a", 24), ("b", 8)]));
}

#[test]
fn centrifuge_gets_every_part_back() {
    let blend = Blend::new(&[("a", 3), ("b", 1), ("c", 2)]).unwrap();
    let mut s = stock(&[("a", 9), ("b", 3), ("c", 6)]);
    let mix = blend.mix(&mut s, u64::MAX).unwrap();
    assert_eq!(s, stock(&[("a", 0), ("b", 0), ("c", 0)]));
    assert_eq!(mix.unmix(), stock(&[("a", 9), ("b", 3), ("c", 6)]));
}

#[test]
fn bad_blends_and_short_stock_change_nothing() {
    assert_eq!(Blend::new(&[("a", 1)]), Err(BlendError::BadRatio));
    assert_eq!(Blend::new(&[("a", 1), ("b", 0)]), Err(BlendError::BadRatio));
    assert_eq!(Blend::new(&[("a", 1), ("a", 2)]), Err(BlendError::BadRatio));
    let blend = Blend::new(&[("a", 3), ("b", 2)]).unwrap();
    let mut s = stock(&[("a", 9), ("b", 1)]);
    assert_eq!(blend.mix(&mut s, 5), Err(BlendError::Short("b".into())));
    assert_eq!(s, stock(&[("a", 9), ("b", 1)]));
    let mut none = stock(&[("a", 9)]);
    assert_eq!(blend.mix(&mut none, 5), Err(BlendError::Short("b".into())));
}

#[test]
fn air_separator_stops_when_either_output_is_full() {
    let y = AirYield {
        nitrogen_ml: 70,
        oxygen_ml: 30,
    };
    assert_eq!(air_batches(y, 700, 300, 100), 10);
    // Oxygen port holds 2 batches only: the machine runs 2 and stops.
    assert_eq!(air_batches(y, 700, 65, 100), 2);
    // A port that cannot take one whole batch stops it at once.
    assert_eq!(air_batches(y, 69, 300, 100), 0);
    assert_eq!(air_batches(y, 0, 0, 100), 0);
    // Wanting fewer batches than the room allows.
    assert_eq!(air_batches(y, 700, 300, 3), 3);
    let e = entry("base:air_separator_t3");
    assert_eq!(e["fields"]["needs_input_pipe"], false);
    assert_eq!(e["fields"]["stops_when_output_full"], true);
}

#[test]
fn still_gives_900_of_1000_and_lists_evaporation() {
    let d = distill(1_000);
    assert_eq!(
        (d.batches, d.water_ml, d.evaporated_ml, d.left_ml),
        (1, 900, 100, 0)
    );
    let big = distill(3_500);
    assert_eq!(
        (big.batches, big.water_ml, big.evaporated_ml, big.left_ml),
        (3, 2_700, 300, 500)
    );
    // Every millilitre is in exactly one place.
    assert_eq!(big.water_ml + big.evaporated_ml + big.left_ml, 3_500);
    assert_eq!(distill(999).water_ml, 0);
    let w = entry("base:distilled_water");
    let r = &w["fields"]["recipes"][0];
    assert_eq!(r["inputs"][0], serde_json::json!(["base:water", 1000]));
    assert_eq!(
        r["outputs"][0],
        serde_json::json!(["base:distilled_water", 900])
    );
    assert_eq!(r["losses"][0], serde_json::json!(["evaporated", 100]));
    assert_eq!(
        w["fields"]["required_by"],
        serde_json::json!(["cooling_circuit", "machine_room", "clean_workshop"])
    );
}
