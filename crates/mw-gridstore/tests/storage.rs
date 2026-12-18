use mw_gridstore::*;

fn full() -> Array {
    let mut a = Array::new(3);
    for _ in 0..4 {
        a.add_unit(0).unwrap()
    }
    a.add_port(3, 1).unwrap();
    a.set_stored_mu(u64::MAX);
    a
}
#[test]
fn empty_boundary_and_hourly_leak() {
    let mut a = full();
    let v = a.view(0, 0);
    assert_eq!(v.capacity_mu, 8_000_000_000);
    assert_eq!(v.leak_per_hour, 14_400);
    assert_eq!(v.hold_ms_full, Some(2_000_000_000));
    let s = a.advance(3_600_000, 0, 0);
    assert_eq!(s.leaked_mu, 14_400_000);
    assert_eq!(a.stored_mu(), 7_985_600_000);
    a.advance(2_000_000_000 - 3_600_001, 0, 0);
    assert_eq!(a.stored_mu(), 4);
    assert_eq!(a.advance(1, 0, 0).leaked_mu, 4);
    assert_eq!(a.advance(1_000, 0, 0), ArrayStep::default());
}
#[test]
fn net_flow_and_passthrough_are_not_double_counted() {
    let mut a = full();
    let v = a.view(60, 96);
    assert_eq!(
        (v.net_per_s, v.time_to_full_or_empty_ms),
        (-40, Some(200_000_000))
    );
    let step = a.advance(200_001_000, 60, 96);
    assert_eq!(a.stored_mu(), 0);
    assert_eq!(step.passed_through_mu, 60_000);
    assert_eq!(
        step.discharged_mu + step.leaked_mu - step.charged_mu,
        8_000_000_000
    );
    a.set_stored_mu(7);
    assert_eq!(a.advance(1, 0, 8).discharged_mu, 7);
    assert_eq!(
        a.view(11, 1).time_to_full_or_empty_ms,
        Some(1 + 7_999_999_990_u64.div_ceil(6))
    );
}
#[test]
fn shell_multi_tier_ports_and_freeze() {
    let mut a = full();
    assert_eq!(a.add_unit(1), Err(ArrayError::ShellTooLow { need: 5 }));
    assert_eq!(a.connect_port(1, 2, 2), Err(ArrayError::PortTierMismatch));
    a.add_port(1, 2).unwrap();
    assert_eq!(a.view(0, 0).max_discharge, 330);
    a.set_broken(true);
    let before = a.clone();
    assert_eq!(a.advance(100_000, 100, 0), ArrayStep::default());
    assert_eq!(a, before);
    a.set_broken(false);
    assert_eq!(a.advance(1, 0, 500).discharged_mu, 330);
}
#[test]
fn single_ms_ports_and_unmetered_filling_slot() {
    let mut c = Cabinet::new(CABINETS[0]);
    c.set_stored_mu(50_000_000);
    assert_eq!(c.port_cap(), 30);
    assert_eq!(c.discharge(40), 30);
    assert_eq!(c.charge(40), 30);
    let mut hand = Cell {
        capacity_units: CELLS[0],
        stored_mu: 0,
    };
    assert_eq!(c.fill_cell(&mut hand), 2_000_000);
    assert_eq!(c.stored_mu(), 48_000_000);
    assert_eq!(hand, Cell::decode(&hand.encode()).unwrap());
    assert_eq!(Cabinet::new(CABINETS[2]).port_cap(), 540);
}
#[test]
fn pumping_draining_and_partial_load() {
    let mut s = Station::new(1000, 20, HeadPolicy::Recompute);
    assert_eq!((s.max_units(), s.round_trip_permille()), (180_000, 720));
    let p = s.advance(2_500_000, 90, 0);
    assert_eq!((p.drawn_mu, p.stored_delta_mu), (225_000_000, 180_000_000));
    assert_eq!(s.advance(1, 90, 0).drawn_mu, 0);
    assert_eq!(s.water(), 1000);
    let mut half = s.clone();
    let t = s.advance(1_800_000, 0, 90);
    assert_eq!(
        (t.delivered_mu, t.stored_delta_mu),
        (162_000_000, -180_000_000)
    );
    assert_eq!(s.stored_mu(), 0);
    assert_eq!(half.advance(3_600_000, 0, 45).delivered_mu, t.delivered_mu);
    assert_eq!(half.stored_mu(), 0);
    assert!(s.set_units(&[PUMP_T4, TURBINE_T4]));
    assert_eq!(s.round_trip_permille(), 782);
    assert_eq!(s.advance(1_000, 810, 0).stored_delta_mu, 688_500);
}
#[test]
fn head_policies_and_structural_pause() {
    for (policy, expected) in [
        (HeadPolicy::Recompute, 112_500),
        (HeadPolicy::BookKeep, 90_000),
    ] {
        let mut s = Station::new(1000, 20, policy);
        s.set_water(500);
        assert_eq!(s.stored_units(), 90_000);
        s.set_head(25);
        assert_eq!((s.max_units(), s.stored_units()), (225_000, expected));
        s.set_head(20);
        assert_eq!(s.stored_units(), 90_000);
    }
    let mut s = Station::new(1000, 20, HeadPolicy::Recompute);
    s.advance(1_000_000, 90, 0);
    s.set_broken(true);
    assert_eq!(s.advance(100_000, 90, 0), StationStep::default());
    s.set_broken(false);
    s.advance(1_499_999, 90, 0);
    assert_eq!(s.advance(1, 90, 0).stored_delta_mu, 72);
    assert_eq!(s.stored_units(), s.max_units());
}
#[test]
fn hydrogen_is_forty_percent_round_trip() {
    assert_eq!(round_trip_permille(&CHAIN), 400);
    assert_eq!(hydrogen_energy_back(1_000_000, &CHAIN), 400_000);
}
