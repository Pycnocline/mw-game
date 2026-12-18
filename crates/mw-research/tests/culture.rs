mod common;
use common::hash;
use mw_research::{Vat, CAP_T2, DOUBLE_MS, HALVE_MS, START};

fn fresh() -> Vat {
    let mut vat = Vat::new(CAP_T2);
    assert!(vat.inoculate());
    assert_eq!(vat.colony(), START);
    assert!(!vat.inoculate());
    vat
}

#[test]
fn yield_is_locked_at_batch_start() {
    let mut v = fresh();
    let mut produced = 0;
    let mut batch = 0;
    let mut starts = Vec::new();
    for second in 1..=160 {
        v.advance(1000, true);
        if second % 30 == 0 {
            assert_eq!(v.colony(), (START << (second / 30)).min(CAP_T2));
        }
        if second % 20 == 0 {
            produced += batch;
            if second < 160 && v.batch_yield() > 0 {
                batch = v.batch_yield();
                starts.push((second, batch));
            }
        }
    }
    assert_eq!(starts, [(60, 1), (80, 1), (100, 2), (120, 4), (140, 4)]);
    assert_eq!(produced, 12);
    assert_eq!(v.next_double_ms(), None);
}

#[test]
fn outages_reset_growth_and_eventually_require_another_sample() {
    let mut v = fresh();
    v.advance(200_000, true);
    v.advance(60_000, false);
    assert_eq!(v.colony(), 80);
    assert_eq!(v.next_halve_ms(), Some(HALVE_MS));
    v.advance(40_000, false);
    assert_eq!(v.next_halve_ms(), Some(20_000));
    let mut recovered = v.clone();
    recovered.advance(29_999, true);
    assert_eq!(recovered.colony(), 80);
    assert_eq!(recovered.next_double_ms(), Some(1));
    recovered.advance(1, true);
    assert_eq!(recovered.colony(), 160);
    for (dt, expected) in [(20_000, 40), (60_000, 20)] {
        v.advance(dt, false);
        assert_eq!(v.colony(), expected);
    }
    assert_eq!(v.batch_yield(), 0);
    v.advance(u64::MAX, false);
    assert_eq!(v.colony(), 0);
    assert!(v.inoculate());
    v.advance(DOUBLE_MS - 1, true);
    v.advance(1, false);
    v.advance(1, true);
    assert_eq!(v.next_double_ms(), Some(DOUBLE_MS - 1));
    v.advance(u64::MAX, true);
    assert_eq!(v.colony(), CAP_T2);
}

#[test]
fn random_vats_match_per_ms_and_restored_splits() {
    for seed in 0..500 {
        let cap = (10 + hash(seed) % 1000) as u32;
        let mut full = Vat::new(cap);
        full.inoculate();
        let mut per_ms = full.clone();
        let mut split = full.clone();
        for i in 0..4 {
            let key = seed * 16 + i * 2;
            let fed = hash(key) < 6000;
            let mut dt = 7 * hash(key + 1);
            let before = full.colony();
            full.advance(dt, fed);
            assert!(full.colony() <= cap && (!fed || full.colony() >= before));
            for _ in 0..dt {
                per_ms.advance(1, fed);
            }
            while dt > 0 {
                let chunk = dt.min(1 + hash(key + dt));
                split.advance(chunk, fed);
                split = Vat::decode(&split.encode()).unwrap();
                dt -= chunk;
            }
            assert_eq!(per_ms.encode(), full.encode());
            assert_eq!(split.encode(), full.encode());
        }
    }
}

#[test]
fn malformed_save_and_cap_too_small() {
    let mut v = Vat::new(9);
    assert!(!v.inoculate());
    let mut bytes = fresh().encode();
    for i in 0..bytes.len() {
        assert!(Vat::decode(&bytes[..i]).is_err());
    }
    bytes[10] = 2;
    assert!(Vat::decode(&bytes).is_err());
    bytes[0] = 0;
    assert!(Vat::decode(&bytes).is_err());
}
