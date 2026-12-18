//! Chest and tank contents round-trip through the payload interface.

use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::Stack;
use mw_payload::{export_payload, import_payload, ItemKeys, Payload, PayloadError};

/// Items 1..=3 are "a", "b", "c".
struct Keys;
impl ItemKeys for Keys {
    fn key_of(&self, item: u32) -> Option<String> {
        (1..=3)
            .contains(&item)
            .then(|| ["a", "b", "c"][item as usize - 1].to_string())
    }
    fn id_of(&self, key: &str) -> Option<u32> {
        ["a", "b", "c"]
            .iter()
            .position(|k| *k == key)
            .map(|i| i as u32 + 1)
    }
}

/// A game where "c" does not exist.
struct NoC;
impl ItemKeys for NoC {
    fn key_of(&self, item: u32) -> Option<String> {
        Keys.key_of(item)
    }
    fn id_of(&self, key: &str) -> Option<u32> {
        Keys.id_of(key).filter(|_| key != "c")
    }
}

fn stocked() -> Chest {
    let mut c = Chest::new(4, 64);
    c.give(Stack { item: 1, count: 64 });
    c.give(Stack { item: 2, count: 10 });
    c.give(Stack { item: 3, count: 5 });
    c
}

#[test]
fn an_empty_chest_or_tank_exports_nothing() {
    assert_eq!(export_payload(&Chest::new(4, 64), &Keys), Ok(None));
    assert_eq!(export_payload(&Tank::new(1000), &Keys), Ok(None));
}

#[test]
fn a_chest_round_trips_into_a_bigger_one_with_the_slots_kept() {
    let p = export_payload(&stocked(), &Keys).unwrap().unwrap();
    assert_eq!((p.domain.as_str(), p.version), ("chest", 1));
    let mut fresh = Chest::new(72, 64);
    import_payload(&mut fresh, &p, &Keys).unwrap();
    assert_eq!(fresh.slots()[..4], stocked().slots()[..]);
    assert_eq!(fresh.total(), 79);
}

#[test]
fn unknown_keys_are_skipped_and_the_rest_arrive() {
    let p = export_payload(&stocked(), &Keys).unwrap().unwrap();
    let mut fresh = Chest::new(4, 64);
    import_payload(&mut fresh, &p, &NoC).unwrap();
    assert_eq!(fresh.total(), 74, "c 没有，a 和 b 到了");
}

#[test]
fn an_entry_that_does_not_fit_fails_the_whole_import_and_changes_nothing() {
    let p = export_payload(&stocked(), &Keys).unwrap().unwrap();
    let mut small = Chest::new(2, 64);
    let err = import_payload(&mut small, &p, &Keys).unwrap_err();
    assert!(matches!(err, PayloadError::Invalid(_)));
    assert_eq!(small.total(), 0, "不留一半");
    let mut tight = Chest::new(4, 8);
    assert!(import_payload(&mut tight, &p, &Keys).is_err());
    assert_eq!(tight.total(), 0);
}

#[test]
fn bad_bytes_and_new_versions_are_refused_cleanly() {
    let mut c = Chest::new(4, 64);
    let cut = Payload {
        domain: "chest".into(),
        version: 1,
        bytes: vec![1, 0, 0, 0, 0],
    };
    assert_eq!(
        import_payload(&mut c, &cut, &Keys),
        Err(PayloadError::Truncated)
    );
    let newer = Payload {
        domain: "chest".into(),
        version: 2,
        bytes: Vec::new(),
    };
    assert_eq!(
        import_payload(&mut c, &newer, &Keys),
        Err(PayloadError::UnknownVersion(2))
    );
    let wrong = Payload {
        domain: "tank".into(),
        version: 1,
        bytes: Vec::new(),
    };
    assert!(matches!(
        import_payload(&mut c, &wrong, &Keys),
        Err(PayloadError::Invalid(_))
    ));
    assert_eq!(c.total(), 0);
}

#[test]
fn a_tank_round_trips_and_refuses_what_does_not_fit() {
    let mut t = Tank::new(12_000);
    t.fill(7, 5_000).unwrap();
    let p = export_payload(&t, &Keys).unwrap().unwrap();
    assert_eq!(p.domain, "tank");
    let mut big = Tank::new(36_000);
    import_payload(&mut big, &p, &Keys).unwrap();
    assert_eq!(big.contents(), Some((7, 5_000)));
    let mut tiny = Tank::new(1_000);
    assert!(matches!(
        import_payload(&mut tiny, &p, &Keys),
        Err(PayloadError::Invalid(_))
    ));
    assert_eq!(tiny.contents(), None);
}
