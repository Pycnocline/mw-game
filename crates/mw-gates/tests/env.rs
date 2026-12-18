use mw_gates::*;

const ENV: Env = Env {
    temp: Temp::Hot,
    pressure: Pressure::None,
    radiation: 2,
};
const SUIT: Suit = Suit {
    insulation: true,
    seal: true,
    shield: 1,
};

#[test]
fn drain_recovery_and_recall() {
    let mut quota = Quota::full();
    assert_eq!(unprotected(&ENV, &SUIT), 1);
    assert_eq!(drain_per_s(&ENV, &SUIT), 2);
    quota.step(&ENV, &SUIT, Place::Outdoors, 200000);
    assert_eq!(quota.units(), 200);
    for units in [400, 600, 600] {
        quota.step(&ENV, &SUIT, Place::Shelter, 10000);
        assert_eq!(quota.units(), units);
    }
    for (suit, rate, duration) in [
        (Suit { shield: 2, ..SUIT }, 1, 600000),
        (
            Suit {
                insulation: false,
                ..SUIT
            },
            3,
            200000,
        ),
    ] {
        let mut quota = Quota::full();
        assert_eq!(drain_per_s(&ENV, &suit), rate);
        assert_eq!(unprotected(&ENV, &suit), rate - 1);
        assert_eq!(
            quota.step(&ENV, &suit, Place::Outdoors, duration - 1),
            QuotaEvent::None
        );
        assert_eq!(quota.milli_units(), u64::from(rate));
        quota = Quota::decode(&quota.encode()).unwrap();
        assert_eq!(
            quota.step(&ENV, &suit, Place::Outdoors, 1),
            QuotaEvent::Recalled { at_ms: duration }
        );
        assert_eq!(
            quota.step(&ENV, &suit, Place::Outdoors, 1000),
            QuotaEvent::None
        );
        assert_eq!(quota.milli_units(), 0);
    }
}

#[test]
fn split_quota_steps() {
    let mut seed = 2u64;
    let mut draw = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed >> 32
    };
    let mut a = Quota::full();
    let mut b = a;
    for _ in 0..300 {
        let suit = Suit {
            insulation: draw() % 2 == 0,
            seal: draw() % 2 == 0,
            shield: (draw() % 3) as u8,
        };
        let place = if draw() % 4 == 0 {
            Place::Shelter
        } else {
            Place::Outdoors
        };
        let mut remaining = draw() % 400000;
        let expected = a.step(&ENV, &suit, place, remaining);
        let mut event = QuotaEvent::None;
        while remaining > 0 {
            let dt = remaining.min(1 + draw() % 5000);
            let next = b.step(&ENV, &suit, place, dt);
            if next != QuotaEvent::None {
                assert_eq!(event, QuotaEvent::None);
                event = next;
            }
            remaining -= dt;
        }
        assert_eq!((b, event), (a, expected));
    }
}

#[test]
fn cabin_does_not_cover_radiation() {
    for cabin in [false, true] {
        assert_eq!(fit_check(&ENV, true, true, 0, cabin), [Missing::Shield(2)]);
    }
    assert!(fit_check(&ENV, false, false, 2, true).is_empty());
    assert_eq!(
        fit_check(&ENV, false, false, FIELD_SHIELD_LIMIT, false),
        [Missing::Insulation, Missing::Seal, Missing::Shield(1)]
    );
}

#[test]
fn gas_fraction_across_seal_changes() {
    assert_eq!(gas_per_min(250), 3);
    for step in [7, 1000, 60000] {
        for (always, units) in [(true, 180), (false, 150)] {
            let mut cabin = Cabin::new(250);
            for (sealed, duration) in [(true, 1800000), (always, 600000), (true, 1200000)] {
                let mut t = 0;
                while t < duration {
                    let dt = step.min(duration - t);
                    cabin.step(sealed, dt);
                    t += dt;
                }
                assert_eq!(cabin.sealed(), sealed);
                cabin = Cabin::decode(&cabin.encode()).unwrap();
            }
            assert_eq!(cabin.consumed_units(), units);
            assert_eq!(cabin.consumed_milli(), u128::from(units) * 1000);
        }
    }
    let mut c = Cabin::new(100);
    c.step(true, 59);
    let mut restored = Cabin::decode(&c.encode()).unwrap();
    restored.step(true, 1);
    assert_eq!(restored.consumed_milli(), 1);
}
