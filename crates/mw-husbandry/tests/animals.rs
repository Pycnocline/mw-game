use mw_genome::{Capacity, Dec, Enc};
use mw_husbandry::*;

fn animals() -> Vec<AnimalDef> {
    let dairy = AnimalDef {
        id: "dairy".into(),
        cycle_ms: 300_000,
        feed_item: "hay".into(),
        feed_micro: 120,
        products: vec![("milk".into(), 1000)],
        gestation_ms: 600000,
        juvenile_ms: 1_200_000,
        cull: vec![],
    };
    let fleece = AnimalDef {
        id: "fleece".into(),
        cycle_ms: 600000,
        products: vec![("wool".into(), 2000)],
        ..dairy.clone()
    };
    let fowl = AnimalDef {
        id: "fowl".into(),
        cycle_ms: 240000,
        feed_item: "grain".into(),
        feed_micro: 30,
        products: vec![("egg".into(), 1000)],
        ..dairy.clone()
    };
    let swine = AnimalDef {
        id: "swine".into(),
        products: vec![],
        cull: vec![("meat".into(), 3), ("hide".into(), 1), ("bone".into(), 1)],
        ..dairy.clone()
    };
    vec![dairy, fleece, fowl, swine]
}
fn trough(n: u32) -> Trough {
    Trough([("hay".into(), n)].into())
}

#[test]
fn offline_pause_and_resupply_start_a_new_deadline() {
    let defs = animals();
    let mut p = Pen::new(4);
    let mut t = trough(360);
    p.add_adult(0, 0).unwrap();
    let milk = |at_ms| PenEvent::Produced {
        at_ms,
        item: "milk".into(),
        n: 1,
    };
    let got = p.advance_to(1_200_000, &defs, &mut t, 100, &Capacity(100));
    assert_eq!(
        got,
        [
            milk(300000),
            milk(600000),
            milk(900000),
            PenEvent::Paused {
                at_ms: 900000,
                species: 0,
                why: PenStall::Feed { missing_micro: 120 }
            }
        ]
    );
    assert_eq!(t, trough(0));
    assert!(p
        .advance_to(1200000, &defs, &mut t, 100, &Capacity(100))
        .is_empty());
    t = trough(120);
    assert!(p
        .advance_to(1200000, &defs, &mut t, 100, &Capacity(100))
        .is_empty());
    assert_eq!(
        p.advance_to(1500000, &defs, &mut t, 100, &Capacity(100))[0],
        milk(1500000)
    );
}

#[test]
fn simultaneous_residents_share_food_in_insertion_order() {
    let defs = animals();
    let mut p = Pen::new(12);
    p.add_adult(1, 0).unwrap();
    p.add_adult(0, 0).unwrap();
    p.add_adult(2, 0).unwrap();
    let mut t = trough(120);
    t.0.insert("grain".into(), 30);
    let got = p.advance_to(600000, &defs, &mut t, 100, &Capacity(100));
    assert!(matches!(got[0], PenEvent::Paused { species: 0, .. }));
    assert_eq!(
        got[1],
        PenEvent::Produced {
            at_ms: 240000,
            item: "egg".into(),
            n: 1
        }
    );
    assert_eq!(
        got[3],
        PenEvent::Produced {
            at_ms: 600000,
            item: "wool".into(),
            n: 2
        }
    );
}

#[test]
fn pregnancy_reserves_capacity_without_slowing_juveniles() {
    let defs = animals();
    let mut p = Pen::new(8);
    let mut t = trough(240);
    p.add_adult(0, 0).unwrap();
    assert_eq!(p.start_breeding(0, 0, &defs, &mut t), Err(PenErr::NoPair));
    p.add_adult(0, 0).unwrap();
    assert_eq!(p.start_breeding(0, 0, &defs, &mut t), Err(PenErr::Full));
    assert_eq!(t, trough(240));
    p.resize(12);
    p.start_breeding(0, 0, &defs, &mut t).unwrap();
    assert_eq!(t, trough(0));
    assert_eq!(p.occupied(), 3);
    assert_eq!(p.add_adult(0, 0), Err(PenErr::Full));
    p.resize(4);
    assert_eq!(p.capacity(), 3);
    t = trough(2400);
    let events = p.advance_to(1_800_000, &defs, &mut t, 150, &Capacity(100));
    assert!(matches!(
        events[0],
        PenEvent::Produced { at_ms: 450000, .. }
    ));
    assert!(events.contains(&PenEvent::Born {
        at_ms: 600000,
        species: 0
    }));
    assert!(events.contains(&PenEvent::Matured {
        at_ms: 1800000,
        species: 0
    }));
    assert_eq!(p.adults(0), 3);
}

#[test]
fn deterministic_cull_preserves_requested_count() {
    let mut p = Pen::new(20);
    for _ in 0..5 {
        p.add_adult(3, 0).unwrap();
    }
    let defs = animals();
    assert_eq!(
        p.cull_to(3, 2, &defs),
        [("meat".into(), 9), ("hide".into(), 3), ("bone".into(), 3)]
    );
    assert_eq!(p.adults(3), 2);
    assert!(p.cull_to(3, 2, &defs).is_empty());
}

#[test]
fn resource_and_space_changes_are_partition_invariant() {
    let defs = animals();
    let mut p = Pen::new(16);
    for species in [0, 0, 1] {
        p.add_adult(species, 0).unwrap();
    }
    p.start_breeding(0, 0, &defs, &mut trough(240)).unwrap();
    let mut q = p.clone();
    let mut now = 0;
    for event in 0..64 {
        let random = mw_genome::roll(mw_genome::RollKey {
            seed: 48,
            subject: 18,
            event,
            purpose: 0,
        });
        let mut t = trough(u32::from(random) % 1000);
        let mut other = t.clone();
        let cap = Capacity(u32::from(random % 5));
        let end = now + u64::from(random) * 100;
        let mut before = Vec::new();
        let mut after = Vec::new();
        for at in [now, end] {
            before.extend(p.advance_to(at, &defs, &mut t, 100, &cap));
        }
        for at in [now, now + (end - now) / 3, end] {
            after.extend(q.advance_to(at, &defs, &mut other, 100, &cap));
            let mut e = Enc::new();
            q.encode(&mut e);
            other.encode(&mut e);
            let bytes = e.finish();
            let mut d = Dec::new(&bytes);
            q = Pen::decode(&mut d).unwrap();
            other = Trough::decode(&mut d).unwrap();
            d.finish().unwrap();
            q.encode(&mut e);
            other.encode(&mut e);
            assert_eq!(e.finish(), bytes);
        }
        assert_eq!(before, after);
        assert_eq!(p, q);
        assert_eq!(t, other);
        assert!(p.occupied() <= p.capacity());
        now = end;
    }
}
