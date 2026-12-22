//! 批量钻机的期望值由速率与成分权重手算。

use mw_oredist::bulk_drill::{bulk_rate, BulkDrill};

#[test]
fn a_batch_splits_by_weight() {
    let mut d = BulkDrill::new(1, &[7, 2, 1]).unwrap();
    // 一型每秒 1000 件，2 秒 2000 件，按 7:2:1 分。
    assert_eq!(d.advance(2_000, u64::MAX), [1400, 400, 200]);
    assert_eq!(d.produced(), 2000);
}

#[test]
fn step_size_does_not_change_the_totals() {
    let mut coarse = BulkDrill::new(2, &[7, 2, 1]).unwrap();
    let whole = coarse.advance(3_333, u64::MAX);
    let mut fine = BulkDrill::new(2, &[7, 2, 1]).unwrap();
    let mut sum = [0u64; 3];
    for _ in 0..1_111 {
        for (s, n) in sum.iter_mut().zip(fine.advance(3, u64::MAX)) {
            *s += n;
        }
    }
    assert_eq!(sum.to_vec(), whole);
    assert_eq!(fine, coarse);
    assert_eq!(whole.iter().sum::<u64>(), 33_330);
}

#[test]
fn a_full_buffer_stops_output_and_restore_continues() {
    let mut d = BulkDrill::new(3, &[1, 1]).unwrap();
    assert_eq!(d.advance(1_000, 10), [5, 5]);
    assert_eq!(d.advance(1_000, 0), [0, 0]);
    let mut back = BulkDrill::restore(3, &[1, 1], d.produced(), d.carry_milli()).unwrap();
    assert_eq!(back.advance(1_000, u64::MAX), [50_000, 50_000]);
}

#[test]
fn unknown_tiers_and_empty_weights_are_rejected() {
    assert_eq!(bulk_rate(4), None);
    assert!(BulkDrill::new(1, &[0, 0]).is_none());
    assert!(BulkDrill::restore(1, &[1], 0, 1_000).is_none());
}
