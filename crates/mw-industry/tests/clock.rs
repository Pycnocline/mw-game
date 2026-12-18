use mw_core::{Delivery, Order, Recipe};
use mw_industry::Line;

const ORDER: Order = Order {
    units: 60,
    batch_units: 3,
};

#[test]
fn a_held_batch_never_runs_while_its_clock_is_frozen() {
    let recipe = Recipe {
        press_batch_ms: 10,
        transport_ms: 4,
        assembly_batch_ms: 8,
    };
    let mut line = Line::new(ORDER, recipe, true).unwrap();
    line.advance_to(13, Some(false)).unwrap();
    for (t, transit, assembling, delivered, next) in [
        (13, 3, 0, 0, Some(14)),
        (14, 0, 3, 0, Some(22)),
        (21, 0, 3, 0, Some(22)),
        (22, 0, 0, 3, None),
        (1_000_000, 0, 0, 3, None),
    ] {
        line.advance_to(t, None).unwrap();
        let s = line.snapshot();
        assert_eq!(s.at_ms, t);
        assert_eq!(
            (s.in_transit, s.assembling, s.delivered),
            (transit, assembling, delivered)
        );
        assert_eq!(s.press_progress_ms, 3);
        assert_eq!(s.delivery, Delivery::PressPowerOff);
        assert_eq!(line.next_internal_event_ms(), next);
    }
    line.advance_to(1_000_001, Some(true)).unwrap();
    line.advance_to(1_000_007, None).unwrap();
    assert_eq!(line.snapshot().press_progress_ms, 9);
    line.advance_to(1_000_008, Some(false)).unwrap();
    let s = line.snapshot();
    assert_eq!((s.pressed, s.pressing, s.in_transit), (6, 0, 3));
}

// A redundant assignment forces the full completion/arrival/allocation path
// at each millisecond. Compare it with observations at irregular intervals.
#[test]
fn sparse_observations_match_millisecond_settlement_with_outages() {
    let mut seed = 7u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed >> 32
    };
    for _ in 0..256 {
        let recipe = Recipe {
            press_batch_ms: 1 + random() % 20,
            transport_ms: 1 + random() % 25,
            assembly_batch_ms: 1 + random() % 20,
        };
        let mut on = random() % 2 == 0;
        let mut sparse = Line::new(ORDER, recipe, on).unwrap();
        let mut reference = sparse.clone();
        let mut now = 0;
        for _ in 0..80 {
            let t = now + 1 + random() % 19;
            for ms in now + 1..t {
                reference.advance_to(ms, Some(on)).unwrap();
            }
            let switch = random() % 5 == 0;
            on ^= switch;
            reference.advance_to(t, Some(on)).unwrap();
            sparse.advance_to(t, switch.then_some(on)).unwrap();
            assert_eq!(sparse, reference, "recipe={recipe:?}, t={t}");
            assert_eq!(sparse.snapshot(), reference.snapshot());
            now = t;
        }
    }
}

#[test]
fn a_real_last_millisecond_event_is_not_an_idle_sentinel() {
    let recipe = Recipe {
        press_batch_ms: 2,
        transport_ms: 3,
        assembly_batch_ms: 4,
    };
    let mut line = Line::new(
        Order {
            units: 1,
            batch_units: 1,
        },
        recipe,
        false,
    )
    .unwrap();
    let last = u64::MAX;
    line.advance_to(last - 9, Some(true)).unwrap();
    line.advance_to(last - 5, None).unwrap();
    line.advance_to(last - 4, None).unwrap();
    assert_eq!(line.next_internal_event_ms(), Some(last));
    line.advance_to(last - 1, None).unwrap();
    assert_eq!(line.snapshot().assembling, 1);
    line.advance_to(last, None).unwrap();
    assert_eq!(line.snapshot().delivered, 1);
    assert_eq!(line.next_internal_event_ms(), None);
}
