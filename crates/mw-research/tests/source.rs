mod common;
use common::hash;
use mw_research::{Chamber, Rod};

const R: Rod = Rod {
    initial: 64,
    half_life_ms: 100_000,
    inserted_ms: 0,
};

#[test]
fn discrete_threshold_and_batch_starts() {
    let mut c = Chamber::new();
    let i = c.insert(R);
    assert_eq!(c.intensity(99_999), 64);
    assert_eq!(c.intensity(100_000), 32);
    assert_eq!(c.intensity(200_000), 16);
    assert_eq!(c.below_at(0, 20), Some(200_000));
    assert_eq!(c.batches_left(0, 20, 30_000), 7);
    let j = c.insert(R);
    assert_eq!(c.intensity(100_000), 64);
    assert_eq!(c.intensity(200_000), 32);
    assert_eq!(c.intensity(300_000), 16);
    assert_eq!(c.batches_left(0, 20, 30_000), 10);
    assert_eq!(c.remove(i), Some(R));
    let b = c.encode();
    c = Chamber::decode(&b).unwrap();
    assert_eq!(c.remove(i), None);
    assert_eq!(c.remove(j), Some(R));
    assert_eq!(c.below_at(99, 20), Some(99));
    for n in 0..b.len() {
        assert!(Chamber::decode(&b[..n]).is_err());
    }
}

#[test]
fn staggered_insertion_and_boundary_queries() {
    let mut c = Chamber::new();
    c.insert(R);
    c.insert(Rod {
        inserted_ms: 50_000,
        ..R
    });
    for t in (50_000..700_000).step_by(5000) {
        assert_eq!(
            c.intensity(t),
            (64 >> (t / 100_000)) + (64 >> ((t - 50_000) / 100_000))
        );
    }
    assert_eq!(c.below_at(0, 60), Some(200_000));
    assert_eq!(c.intensity(u64::MAX), 0);
    assert_eq!(c.below_at(0, 0), None);
    assert_eq!(c.batches_left(0, 20, 0), 0);
    assert_eq!(
        c.insert(Rod {
            half_life_ms: 0,
            ..R
        }),
        usize::MAX
    );
    c.insert(Rod {
        inserted_ms: u64::MAX - 1,
        ..R
    });
    assert_eq!(c.below_at(u64::MAX, 1), None);
}

#[test]
fn first_insufficient_ms_matches_scan() {
    for seed in 0..500 {
        let mut c = Chamber::new();
        for i in 0..4 {
            let key = 100 * seed + i * 3;
            c.insert(Rod {
                initial: hash(key) as u32,
                half_life_ms: hash(key + 1) % 40 + 1,
                inserted_ms: hash(key + 2) % 100,
            });
        }
        let threshold = hash(seed) + 1;
        let now = hash(seed + 5) % 150;
        let expected = (now..=750).find(|&t| c.intensity(t) < threshold);
        assert_eq!(c.below_at(now, threshold), expected);
        let mut prev = c.intensity(100);
        for t in 101..=750 {
            let n = c.intensity(t);
            assert!(n <= prev);
            prev = n;
        }
    }
}
