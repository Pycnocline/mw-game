//! 驱动：接得上、停得准、和更新次数无关。
use mw_motion::{Drive, DriveError, DriveState, Time};

fn at(ms: i64) -> Time {
    Time::from_ms(ms)
}

/// 手算：120 秒一圈，从 10 秒起，70 秒时正好走了半圈。
#[test]
fn steady_turning_follows_the_clock() {
    let d = Drive::steady(10_000, 0.0, 1.0 / 120.0);
    let (place, rate) = d.at(at(70_000));
    assert!((place - 0.5).abs() < 1e-12 && (rate - 1.0 / 120.0).abs() < 1e-15);
    assert_eq!(d.at(at(0)).0, 0.0, "开始之前停在起点");
}

/// 手算：4 秒内从 0 加到每秒 1，平均速度是一半，走 2；再过 3 秒共走 5。
#[test]
fn speeding_up_covers_half_the_distance() {
    let d = Drive::resting(0.0).retarget(1_000, 1.0, 4_000);
    assert!((d.at(at(5_000)).0 - 2.0).abs() < 1e-12);
    assert!((d.at(at(8_000)).0 - 5.0).abs() < 1e-12);
    // 变速过半时速度正好一半，走了 4×(1/8-1/32)=0.375。
    let (place, rate) = d.at(at(3_000));
    assert!((rate - 0.5).abs() < 1e-12 && (place - 0.375).abs() < 1e-12);
}

#[test]
fn rate_is_the_slope_of_the_place() {
    let base = Drive::steady(0, 0.3, -0.02);
    let cases = [
        base.retarget(500, 0.05, 3_000),
        base.park(500, 4, 3_000, 0.01),
        Drive::resting(0.1).park(500, 4, 1_000, 0.01),
    ];
    for d in cases {
        for ms in (600..60_000).step_by(97) {
            let (a, b) = (d.at(at(ms - 1)).0, d.at(at(ms + 1)).0);
            let miss = (b - a) / 0.002 - d.at(at(ms)).1;
            assert!(miss.abs() < 1e-5, "{ms} 毫秒处差 {miss}");
        }
    }
}

#[test]
fn a_new_segment_joins_without_a_jump() {
    let mut d = Drive::steady(0, 0.0, 0.01);
    for (i, target) in [0.03, 0.0, -0.02, 0.01].into_iter().enumerate() {
        let now = 1_000 + 1_700 * i as i64;
        let next = d.retarget(now, target, 3_000);
        let (a, b) = (d.at(at(now)), next.at(at(now)));
        assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12);
        d = next;
    }
}

#[test]
fn parking_stops_exactly_on_a_quarter_and_never_backs_up() {
    for rate in [1.0 / 120.0, -1.0 / 75.0, 1.0 / 24.0, 0.0] {
        for start in 0..40 {
            let d = Drive::steady(0, f64::from(start) * 0.0271, rate);
            let p = d.park(7_300, 4, 3_000, 0.01);
            let end = 7_300 + i64::from(p.state().over_ms);
            assert!(p.settled(at(end)) && end - 7_300 >= 3_000);
            let (place, left) = p.at(at(end));
            assert_eq!((place * 4.0).fract(), 0.0, "停在 {place}");
            assert_eq!(left, 0.0);
            let forward = if rate < 0.0 { -1.0 } else { 1.0 };
            for k in 0..200 {
                let ms = 7_300 + (end - 7_300) * k / 200;
                assert!(p.at(at(ms)).1 * forward >= -1e-9, "倒着走了");
            }
        }
    }
}

#[test]
fn parking_when_already_aligned_stays_put() {
    let p = Drive::resting(0.75).park(100, 4, 2_000, 0.01);
    for ms in [100, 900, 5_000] {
        assert!((p.at(at(ms)).0 - 0.75).abs() < 1e-12);
    }
}

#[test]
fn saved_numbers_give_back_the_same_motion() {
    let d = Drive::steady(0, 0.2, 0.01).retarget(4_321, -0.03, 2_500);
    let back = Drive::try_from(d.state()).expect("自己存的状态有效");
    for ms in (0..50_000).step_by(613) {
        assert_eq!(d.at(at(ms)), back.at(at(ms)));
    }
}

#[test]
fn broken_numbers_are_refused() {
    let good = Drive::resting(0.0).state();
    let bad = |s: DriveState| Drive::try_from(s).unwrap_err();
    assert_eq!(
        bad(DriveState {
            from: f64::NAN,
            ..good
        }),
        DriveError::NotFinite
    );
    assert_eq!(bad(DriveState { over_ms: 0, ..good }), DriveError::NoRamp);
}
