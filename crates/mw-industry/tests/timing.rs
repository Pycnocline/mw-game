use mw_core::{Delivery, Order, Recipe};
use mw_industry::Line;

const ORDER: Order = Order {
    units: 56,
    batch_units: 7,
};
const RECIPE: Recipe = Recipe {
    press_batch_ms: 10,
    transport_ms: 15,
    assembly_batch_ms: 12,
};

#[test]
fn a_pause_at_zero_does_not_create_work_in_progress() {
    let mut line = Line::new(ORDER, RECIPE, false).unwrap();
    assert_eq!(line.snapshot().pressing, 0);
    assert_eq!(line.snapshot().delivery, Delivery::PressPowerOff);
    line.advance_to(19, Some(true)).unwrap();
    assert_eq!(line.snapshot().pressing, 7);
    assert_eq!(line.snapshot().press_progress_ms, 0);
    assert_eq!(line.snapshot().delivery, Delivery::At(140));
}

#[test]
fn an_indefinite_outage_drains_only_the_dispatched_batches() {
    let mut line = Line::new(ORDER, RECIPE, true).unwrap();
    line.advance_to(31, Some(false)).unwrap();
    line.advance_to(u64::MAX, None).unwrap();
    let s = line.snapshot();
    assert_eq!(s.pressed, 21);
    assert_eq!(s.delivered, 21);
    assert_eq!(s.pressing, 7);
    assert_eq!(s.press_progress_ms, 1);
    assert_eq!(s.delivery, Delivery::PressPowerOff);
    assert_eq!(line.completed_at_ms(), None);
    assert_eq!(line.next_internal_event_ms(), None);
}

#[test]
fn same_time_is_idempotent_and_rewind_does_not_mutate() {
    let mut line = Line::new(ORDER, RECIPE, true).unwrap();
    line.advance_to(10, Some(false)).unwrap();
    let at_boundary = line.clone();
    assert_eq!(line.snapshot().pressing, 0);
    assert_eq!(line.snapshot().in_transit, 7);
    line.advance_to(10, None).unwrap();
    assert!(line.advance_to(9, None).is_err());
    assert!(line.advance_to(10, Some(true)).is_err());
    assert_eq!(line, at_boundary);
}

#[test]
fn invalid_quantities_durations_and_deadlines_fail_before_execution() {
    for (units, batch_units) in [(0, 1), (4, 0), (9, 2)] {
        assert!(Line::new(Order { units, batch_units }, RECIPE, true).is_err());
    }
    for recipe in [
        Recipe {
            press_batch_ms: 0,
            ..RECIPE
        },
        Recipe {
            transport_ms: 0,
            ..RECIPE
        },
        Recipe {
            assembly_batch_ms: 0,
            ..RECIPE
        },
        Recipe {
            transport_ms: u64::MAX,
            ..RECIPE
        },
    ] {
        assert!(Line::new(ORDER, recipe, true).is_err());
    }
}

#[test]
fn a_restore_may_finish_exactly_at_the_clock_limit() {
    let order = Order {
        units: 1,
        batch_units: 1,
    };
    let mut line = Line::new(order, RECIPE, false).unwrap();
    let last = u64::MAX - 37;
    assert_eq!(line.command_time_limit_ms(), last);
    let before = line.clone();
    assert!(line.advance_to(last + 1, Some(true)).is_err());
    assert_eq!(line, before);
    line.advance_to(last, Some(true)).unwrap();
    assert_eq!(line.snapshot().delivery, Delivery::At(u64::MAX));
    line.advance_to(u64::MAX, None).unwrap();
    assert_eq!(line.completed_at_ms(), Some(u64::MAX));
}
