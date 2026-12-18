use mw_console_series::{Bucket, Resolution::*, Series, SeriesError::*};
#[test]
fn accumulate_and_gaps() {
    let mut s = Series::new();
    for (t, v) in [(0, 10), (30000, 20), (60000, 5)] {
        s.record(t, v).unwrap()
    }
    assert_eq!(
        s.query(Minute, 0, 60000),
        [Bucket {
            start_ms: 0,
            count: 2,
            sum: 30,
            min: 10,
            max: 20,
            last: 20
        }]
    );
    assert_eq!(
        s.latest(Minute),
        Some(Bucket {
            start_ms: 60000,
            count: 1,
            sum: 5,
            min: 5,
            max: 5,
            last: 5
        })
    );
    assert_eq!(
        s.latest(Hour),
        Some(Bucket {
            start_ms: 0,
            count: 3,
            sum: 35,
            min: 5,
            max: 20,
            last: 5
        })
    );
    let mut g = Series::new();
    g.record(0, 1).unwrap();
    g.record(300000, 2).unwrap();
    assert_eq!(g.query(Minute, 0, 360000).len(), 2);
    assert!(g.query(Minute, 1, 300000).is_empty());
    assert!(g.query(Day, 1, 0).is_empty());
}
#[test]
fn ring_retention() {
    let mut s = Series::new();
    for i in 0..1500 {
        s.record(i * 60000, 1).unwrap()
    }
    let m = s.query(Minute, 0, u64::MAX);
    assert_eq!((m.len(), m[0].start_ms), (1440, 3600000));
    assert_eq!(s.query(Hour, 0, u64::MAX).len(), 25);
    assert!(s.query(Minute, 0, 3600000).is_empty());
}
#[test]
fn exact_time_and_saturation() {
    let mut s = Series::new();
    s.record(100, i64::MAX).unwrap();
    let before = s.encode();
    s = Series::decode(&before).unwrap();
    assert_eq!(s.record(99, -2), Err(TimeWentBack));
    assert_eq!(s.encode(), before);
    s.record(100, i64::MAX).unwrap();
    assert_eq!(s.latest(Minute).unwrap().sum, i64::MAX);
    s.record(u64::MAX, i64::MIN).unwrap();
    s.record(u64::MAX, -9).unwrap();
    assert_eq!(s.latest(Day).unwrap().sum, i64::MIN);
    assert_eq!(Series::decode(&s.encode()), Ok(s));
}
#[test]
fn verified_bytes() {
    let mut s = Series::new();
    let empty = s.encode();
    assert_eq!(empty.len(), 23);
    assert_eq!(Series::decode(&empty), Ok(s.clone()));
    for i in 0..5 {
        s.record(i * 86400001, -3).unwrap()
    }
    let bytes = s.encode();
    let copy = Series::decode(&bytes).unwrap();
    for r in [Minute, Hour, Day] {
        assert_eq!(s.query(r, 0, u64::MAX), copy.query(r, 0, u64::MAX))
    }
    for i in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[i] ^= 1;
        assert_eq!(
            Series::decode(&bad),
            Err(if i == 0 { Version } else { Corrupt })
        );
        assert!(Series::decode(&bytes[..i]).is_err());
    }
    let mut bad = bytes;
    bad[0] = 2;
    assert_eq!(Series::decode(&bad), Err(Version));
}
#[test]
fn ten_million_bounded() {
    let mut s = Series::new();
    for i in 0..10_000_000 {
        s.record(i * 5000, i as i64).unwrap()
    }
    let bytes = s.encode();
    assert_eq!(bytes.len(), 23 + 2525 * 44);
    assert!(bytes.len() < 200 * 1024);
    assert_eq!(Series::decode(&bytes), Ok(s));
}
#[test]
fn seeded_rollup() {
    let mut s = Series::new();
    let mut seed = 504u64;
    let mut at = 0;
    for _ in 0..10000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        at += seed % 8000;
        s.record(at, (seed % 2001) as i64 - 1000).unwrap();
    }
    for r in [Minute, Hour, Day] {
        assert_eq!(
            s.query(r, 0, u64::MAX).iter().map(|b| b.count).sum::<u32>(),
            10000
        );
    }
    for h in s.query(Hour, 0, u64::MAX) {
        assert_eq!(
            h.sum,
            s.query(Minute, h.start_ms, h.start_ms + 3600000)
                .iter()
                .map(|b| b.sum)
                .sum::<i64>()
        );
    }
}
