use mw_genome::*;

#[test]
fn climate_checks_measure_distance_to_nearest_edge_in_order() {
    let w = Window {
        temp: 2,
        temp_tol: 1,
        humid: 1,
        humid_tol: 0,
    };
    let c = Climate { temp: 2, humid: 1 };
    assert_eq!(w.check(c), Ok(()));
    assert_eq!(w.check(c.shifted(-2, 0)), Err(vec![EnvMiss::TempLow(1)]));
    assert_eq!(w.check(c.shifted(2, 0)), Err(vec![EnvMiss::TempHigh(1)]));
    let cold = c.shifted(i8::MIN, i8::MIN);
    let warm = c.shifted(i8::MAX, i8::MAX);
    assert_eq!(cold, Climate { temp: 0, humid: 0 });
    assert_eq!(warm, Climate { temp: 4, humid: 2 });
    assert_eq!(
        w.check(cold),
        Err(vec![EnvMiss::TempLow(1), EnvMiss::HumidLow(1)])
    );
    assert_eq!(
        w.check(warm),
        Err(vec![EnvMiss::TempHigh(1), EnvMiss::HumidHigh(1)])
    );
    assert_eq!(w.widened(1).check(cold), Ok(()));
    assert_eq!(w.widened(255).check(warm), Ok(()));
}

#[test]
fn space_is_checked_for_the_entire_batch() {
    let outputs = [("comb", 1), ("princess", 1), ("drone", 2)];
    assert_eq!(Capacity(1).short_by(&outputs), [("*".into(), 3)]);
    assert!(Capacity(4).short_by(&outputs).is_empty());
    assert_eq!(
        Capacity(u32::MAX).short_by(&[("a", u32::MAX), ("b", 2)]),
        [("*".into(), 2)]
    );
}

#[test]
fn partial_items_survive_save_and_segmented_advances() {
    let mut bulk = Accum::default();
    assert_eq!(bulk.peek(400, 130, 12), 6);
    assert_eq!(bulk.rem, 0);
    assert_eq!(bulk.add(400, 130, 12), 6);
    assert_eq!(bulk.rem, 24_000);
    let mut step = Accum::default();
    assert_eq!((0..12).map(|_| step.add(400, 130, 1)).sum::<u32>(), 6);
    assert_eq!(step, bulk);
    let mut start = Accum::default();
    let got = start.add(400, 130, 5);
    let bytes = Enc::new().u8(1).u32(start.rem).finish();
    let mut d = Dec::new(&bytes);
    assert_eq!(d.u8(), Ok(1));
    let mut restored = Accum {
        rem: d.u32().unwrap(),
    };
    assert_eq!(restored.add(400, 130, 7) + got, 6);
    assert_eq!(restored, bulk);
    assert_eq!(restored.add(u32::MAX, 0, u32::MAX), 0);
    assert_eq!(restored, bulk);
}

#[test]
fn capped_output_drops_old_remainder_only_when_exceeded() {
    let mut x = Accum::default();
    assert_eq!(
        x.add_capped(500, 220, 1),
        Payout {
            items: 1,
            discarded: 10_000
        }
    );
    assert_eq!(x.rem, 0);
    assert_eq!(x.add_capped(500, 180, 1), Payout::default());
    assert_eq!(x.rem, 90_000);
    assert_eq!(
        x.add_capped(500, 200, 1),
        Payout {
            items: 1,
            discarded: 0
        }
    );
    assert_eq!(x.rem, 90_000);
    assert_eq!(
        x.add_capped(500, 220, 1),
        Payout {
            items: 1,
            discarded: 100_000
        }
    );
    assert_eq!(x.rem, 0);
}

#[test]
fn large_advances_have_an_exact_remainder_even_when_items_saturate() {
    let mut x = Accum { rem: 99_999 };
    let m = u32::MAX;
    assert_eq!(x.add(m, m, m), m);
    let a = u64::from(m) % ACC_UNIT;
    let expected = (a * a % ACC_UNIT * a + 99_999) % ACC_UNIT;
    assert_eq!(u64::from(x.rem), expected);
    let mut paid = Accum { rem: 99_999 };
    let got = paid.add_capped(m, m, 0);
    assert_eq!(got.discarded, u64::from(m) * u64::from(m) + 99_999);
    assert_eq!(paid.rem, 0);
}
