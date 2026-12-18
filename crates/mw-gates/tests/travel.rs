use mw_gates::*;
use std::collections::BTreeSet;

#[test]
fn access_and_fuel() {
    assert_eq!(flight_fuel(2, 250), 140);
    assert_eq!(flight_fuel(2, 0), 80);
    assert_eq!(flight_fuel(2, 100), 100);
    assert_eq!(flight_fuel(2, 101), 120);
    assert_eq!(
        check_clearance(1, Clearance(2)),
        Err(AccessError::InsufficientClearance { need: 2 })
    );
    assert_eq!(check_clearance(2, Clearance(2)), Ok(()));
    assert_eq!(
        fuel_check(200, 140, 80),
        FuelCheck::ShortForReturn { missing: 20 }
    );
    assert_eq!(fuel_check(100, 140, 80), FuelCheck::ShortForOutbound);
    assert_eq!(fuel_check(220, 140, 80), FuelCheck::Enough);
    assert_eq!(
        fuel_check(u64::MAX, u64::MAX, 50),
        FuelCheck::ShortForReturn { missing: 50 }
    );
    assert_eq!(landing(10, &[], Some(3)), 10);
    assert_eq!(landing(10, &[1, 3], Some(3)), 3);
}

#[test]
fn launcher_cadence() {
    let l = Launcher::default();
    let first = Capsule {
        cargo: 300,
        fuel: 140,
        depart_ms: 600000,
        arrive_ms: 720000,
    };
    assert_eq!(launch(&l, 0, 300, 2), Some(first));
    assert_eq!(
        launch(&l, 1, 300, 2),
        Some(Capsule {
            depart_ms: 1200000,
            arrive_ms: 1320000,
            ..first
        })
    );
    assert_eq!(launch(&l, 0, 0, 2), None);
    assert_eq!(launch(&l, 0, 900, 2).unwrap().cargo, 400);
    assert_eq!(launch(&l, u64::MAX, 300, 2), None);
}

#[test]
fn station_cost_and_arrival() {
    assert_eq!(thrust(6), 60);
    assert_eq!(min_thrust(1200), 24);
    assert_eq!(leg_seconds(1200, 60), 600);
    assert_eq!(leg_seconds(1201, 60), 630);
    assert_eq!(leg_fuel(1200), 60);
    assert_eq!(can_depart(1200, 20), Err(4));
    assert_eq!(can_depart(1200, 24), Ok(()));
    assert_eq!(SURFACE_TRIP_FUEL * 2, 40);
    assert_eq!(flight_fuel(2, 0) * 2, 160);
    assert_eq!(capsule_arrival(360000, 600000), 600000);
    assert_eq!(capsule_arrival(700000, 600000), 700000);
}

#[test]
fn bijective_address_and_book() {
    let mut seen = BTreeSet::new();
    for i in 0..=100000 {
        let address = allocate_address(-3, i);
        assert!(seen.insert(address));
        let text = address_text(address);
        assert_eq!(text.len(), 8);
        assert_eq!(parse_address(&text.to_ascii_lowercase()), Some(address));
    }
    assert_ne!(allocate_address(-3, 1), allocate_address(3, 1));
    assert_eq!(address_text(Address((1 << 40) - 1)), "ZZZZZZZZ");
    assert_eq!(address_text(Address(32)), "00000010");
    for s in [
        "",
        "0000000",
        "000000000",
        "0000000O",
        "1234567I",
        "0000000L",
        "1234567U",
        "AB中文",
    ] {
        assert_eq!(parse_address(s), None);
    }
    let mut book = AddressBook::default();
    for i in 0..12 {
        book.add(Address(i), "接收站").unwrap();
    }
    assert_eq!(book.add(Address(0), "重复"), Err(BookError::Duplicate));
    assert_eq!(book.add(Address(12), "远方"), Err(BookError::Full));
    assert!(book.remove(Address(0)));
    assert!(!book.remove(Address(0)));
    book.add(Address(12), "远方").unwrap();
    assert!(book.contains(Address(1)));
    assert_eq!(book.entries()[0].0, Address(1));
    assert_eq!(book.entries()[11], (Address(12), "远方".into()));
    assert_eq!(AddressBook::decode(&book.encode()).unwrap(), book);
    assert_eq!(copy_card_cost(true, true), Ok(1));
    assert_eq!(copy_card_cost(false, true), Ok(1));
    assert_eq!(copy_card_cost(true, false), Err(CopyError::SharingDisabled));
}
