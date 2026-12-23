//! Busbars and terminals: segments of any tier share one bus, limits are
//! whole-batch, plain blocks go straight and long stretches need relays.

mod busbar_rig;
use busbar_rig::*;
use mw_machine::MAX_SPAN;
use mw_world::AIR;
use mw_world::{coord, BlockPos};

/// gen(0) cable(1,2) terminal(3) bus(4..=8) terminal(9) cable(10,11)
fn line(site: &mut Site) {
    site.put(at(0), GEN);
    for x in [1, 2, 10, 11] {
        site.put(at(x), CABLE);
    }
    site.put(at(3), TERM_T3);
    for x in 4..=8 {
        site.put(at(x), BUS);
    }
    site.put(at(9), TERM_T1);
}

#[test]
fn bus_carries_a_high_tier_segment_into_a_low_tier_one() {
    let mut site = Site::new(3, 1_000);
    line(&mut site);
    site.supply(at(0), 1_000);
    // The tier 1 terminal takes 30 * 4 = 120. Whole batches: 100 and 20 fit,
    // the third 10 does not, and the next one stays cut off.
    let granted = site.load(at(11), &[100, 20, 10]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![100, 20, 0]);
    let flows = site.factory.plant.flows();
    assert_eq!(flows.source_out, vec![120]);
}

#[test]
fn bus_does_not_carry_when_a_terminal_has_no_cable_or_the_bus_is_cut() {
    let mut site = Site::new(3, 1_000);
    line(&mut site);
    site.supply(at(0), 1_000);
    let granted = site.load(at(11), &[50]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![50]);
    site.put(at(6), AIR);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![0]);
    site.put(at(6), BUS);
    site.run(3_000);
    assert_eq!(*granted.lock().unwrap(), vec![50]);
}

#[test]
fn plain_bus_cannot_turn_but_a_relay_can() {
    let mut site = Site::new(3, 1_000);
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    site.put(at(2), TERM_T3);
    // The bus goes up and over: x=3, then up to y=16, then x=4.
    let up = |x: i32, y: i32| BlockPos::new(coord(x), coord(y), 0);
    site.put(up(3, 15), BUS);
    site.put(up(3, 16), BUS);
    site.put(up(4, 16), BUS);
    site.put(up(5, 16), TERM_T1);
    site.put(up(6, 16), CABLE);
    site.supply(at(0), 1_000);
    let granted = site.load(up(6, 16), &[40]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0], "a plain block turned");
    site.put(up(3, 16), RELAY);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![40]);
}

#[test]
fn a_plain_stretch_longer_than_the_span_is_cut_and_a_relay_restores_it() {
    let mut site = Site::new(3, 1_000);
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    site.put(at(2), TERM_T3);
    let last = 3 + MAX_SPAN as i32; // one block too many
    for x in 3..=last {
        site.put(at(x), BUS);
    }
    site.put(at(last + 1), TERM_T1);
    site.put(at(last + 2), CABLE);
    site.supply(at(0), 1_000);
    let granted = site.load(at(last + 2), &[40]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0]);
    site.put(at(3 + 32), RELAY);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![40]);
}

#[test]
fn a_terminal_can_sit_right_against_a_generator_without_a_cable() {
    let mut site = Site::new(3, 1_000);
    site.put(at(0), GEN);
    site.put(at(1), TERM_T3);
    for x in 2..=6 {
        site.put(at(x), BUS);
    }
    site.put(at(7), TERM_T1);
    site.put(at(8), CABLE);
    site.supply(at(0), 1_000);
    let granted = site.load(at(8), &[100]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![100]);
}
