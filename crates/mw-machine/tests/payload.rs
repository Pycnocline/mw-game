//! Machine contents as an item payload: keys not ids, empty gives nothing, and a
//! failed import leaves the machine as it was.
mod common;
use common::*;
use mw_machine::*;
use mw_payload::{export_payload, import_payload, ItemKeys, Payload, PayloadError};

struct Keys(Vec<(u32, &'static str)>);

impl ItemKeys for Keys {
    fn key_of(&self, item: u32) -> Option<String> {
        self.0.iter().find(|k| k.0 == item).map(|k| k.1.to_string())
    }
    fn id_of(&self, key: &str) -> Option<u32> {
        self.0.iter().find(|k| k.1 == key).map(|k| k.0)
    }
}

fn keys() -> Keys {
    Keys(vec![(ORE, "ore"), (PLATE, "plate")])
}

#[test]
fn an_empty_machine_exports_nothing() {
    let m = machine(1, 1, 0, 100);
    assert_eq!(export_payload(&m, &keys()).unwrap(), None);
}

#[test]
fn stock_and_unfinished_inputs_round_trip_by_key() {
    let mut m = machine(1, 1, 0, 100);
    m.insert(ORE, 5);
    m.output.insert(PLATE, 3);
    let p = export_payload(&m, &keys()).unwrap().unwrap();
    assert_eq!((p.domain.as_str(), p.version), ("machine", 1));
    // A different item table: the ids changed, the keys did not.
    let other = Keys(vec![(50, "ore"), (60, "plate")]);
    let mut fresh = machine(1, 1, 1, 100);
    import_payload(&mut fresh, &p, &other).unwrap();
    assert_eq!((fresh.input.count(50), fresh.output.count(60)), (5, 3));
}

#[test]
fn a_running_batch_goes_back_to_the_input_side() {
    let mut m = machine(3, 1, 0, 100);
    m.insert(ORE, 150);
    m.set_order(stamp(), 1, 0).unwrap();
    let mut p = plant(1000);
    let id = p.add_machine(m);
    p.advance_to(100).unwrap();
    let m = p.machine(id);
    assert_eq!(m.input.count(ORE), 50);
    let payload = export_payload(&*m, &keys()).unwrap().unwrap();
    let mut fresh = machine(1, 1, 1, 1000);
    import_payload(&mut fresh, &payload, &keys()).unwrap();
    assert_eq!(fresh.input.count(ORE), 150);
}

#[test]
fn a_failed_import_leaves_the_machine_untouched() {
    let mut m = machine(1, 1, 0, 100);
    m.insert(ORE, 5);
    let p = export_payload(&m, &keys()).unwrap().unwrap();
    // Too new, wrong domain, truncated, output too small: none leaves a trace.
    let mut fresh = machine(1, 1, 1, 2);
    let mut bad = p.clone();
    bad.version = 9;
    assert_eq!(
        import_payload(&mut fresh, &bad, &keys()),
        Err(PayloadError::UnknownVersion(9))
    );
    let other = Payload {
        domain: "chest".into(),
        ..p.clone()
    };
    assert!(import_payload(&mut fresh, &other, &keys()).is_err());
    let cut = Payload {
        bytes: p.bytes[..p.bytes.len() - 3].to_vec(),
        ..p.clone()
    };
    assert_eq!(
        import_payload(&mut fresh, &cut, &keys()),
        Err(PayloadError::Truncated)
    );
    assert!(fresh.input.items().is_empty() && fresh.output.items().is_empty());
    let mut m2 = machine(1, 1, 2, 100);
    m2.output.insert(PLATE, 1);
    let mut full = machine(1, 1, 3, 100);
    full.output.insert(PLATE, 1);
    assert!(import_payload(&mut full, &p, &keys()).is_err());
    assert_eq!(full.input.count(ORE), 0);
}

#[test]
fn keys_the_table_does_not_know_are_skipped() {
    let mut m = machine(1, 1, 0, 100);
    m.insert(ORE, 4);
    m.output.insert(PLATE, 2);
    let p = export_payload(&m, &keys()).unwrap().unwrap();
    let only_plate = Keys(vec![(9, "plate")]);
    let mut fresh = machine(1, 1, 1, 100);
    import_payload(&mut fresh, &p, &only_plate).unwrap();
    assert_eq!((fresh.input.items().len(), fresh.output.count(9)), (0, 2));
}
