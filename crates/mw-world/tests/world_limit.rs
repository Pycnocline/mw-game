//! 世界水平边界常量与辅助函数的单元测试。

use mw_world::{
    clamp_horizontal_f32, floor_to_coord, in_horizontal_bounds, in_horizontal_bounds_f64,
    pos_in_horizontal_f32, HORIZONTAL_LIMIT, HORIZONTAL_LIMIT_F32, WORLD_LIMIT,
};

#[test]
fn constants_match_pre_wide_contract() {
    assert_eq!(WORLD_LIMIT, 100_000_000_000);
    assert_eq!(HORIZONTAL_LIMIT, i32::MAX as i64);
    assert!((HORIZONTAL_LIMIT_F32 as f64) <= HORIZONTAL_LIMIT as f64);
    const {
        assert!(HORIZONTAL_LIMIT_F32 > 30_000_000.0);
    }
}

#[test]
fn integer_and_float_bounds_reject_overflow_and_non_finite() {
    assert!(in_horizontal_bounds(HORIZONTAL_LIMIT, -HORIZONTAL_LIMIT));
    assert!(!in_horizontal_bounds(HORIZONTAL_LIMIT + 1, 0));
    assert!(!in_horizontal_bounds(0, -HORIZONTAL_LIMIT - 1));
    assert!(in_horizontal_bounds(40_000_000, -40_000_000));

    assert!(in_horizontal_bounds_f64(HORIZONTAL_LIMIT as f64, 0.0));
    assert!(!in_horizontal_bounds_f64(1e30, 0.0));
    assert!(!in_horizontal_bounds_f64(f64::NAN, 0.0));
    assert!(!in_horizontal_bounds_f64(f64::INFINITY, 0.0));
    assert!(!in_horizontal_bounds_f64(0.0, f64::NEG_INFINITY));
}

#[test]
fn clamp_and_floor_helpers_never_truncate_silently() {
    assert_eq!(clamp_horizontal_f32(100.0), (100.0, false));
    assert_eq!(clamp_horizontal_f32(1e30), (HORIZONTAL_LIMIT_F32, true));
    assert_eq!(clamp_horizontal_f32(-1e30), (-HORIZONTAL_LIMIT_F32, true));
    assert_eq!(clamp_horizontal_f32(f32::NAN), (0.0, true));
    assert_eq!(clamp_horizontal_f32(f32::INFINITY), (0.0, true));

    assert!(pos_in_horizontal_f32([HORIZONTAL_LIMIT_F32, 64.0, 0.0]));
    assert!(!pos_in_horizontal_f32([1e30, 64.0, 0.0]));
    assert!(!pos_in_horizontal_f32([f32::NAN, 64.0, 0.0]));
    assert!(!pos_in_horizontal_f32([f32::INFINITY, 64.0, 0.0]));
    assert!(!pos_in_horizontal_f32([i32::MAX as f32, 64.0, 0.0]));

    assert_eq!(floor_to_coord(-0.5), Some(-1));
    assert_eq!(floor_to_coord(HORIZONTAL_LIMIT as f64), Some(i32::MAX));
    assert_eq!(floor_to_coord(HORIZONTAL_LIMIT as f64 + 1.0), None);
    assert_eq!(floor_to_coord(i32::MIN as f64), None);
    assert_eq!(floor_to_coord(1e30), None);
    assert_eq!(floor_to_coord(f64::NAN), None);
    assert_eq!(floor_to_coord(f64::INFINITY), None);
}
