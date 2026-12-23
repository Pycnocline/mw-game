//! 坐标换算与字节格式：两种宽度下都要成立。

use mw_coord::{
    coord, delta, dist_sq, fixed_at, floor, from_i64, put, put3, put_fixed, shift, take, take3,
    Coord, HORIZONTAL_LIMIT, LEN, WIDE,
};

fn samples() -> Vec<Coord> {
    let far = Coord::try_from(HORIZONTAL_LIMIT).unwrap();
    let mut v = vec![0, 1, -1, 63, 64, -64, -65, 8191, -8193, far, -far];
    v.extend([Coord::MIN, Coord::MAX]);
    v
}

#[test]
fn bytes_round_trip_and_near_coords_stay_small() {
    for v in samples() {
        let mut out = Vec::new();
        put(&mut out, v);
        out.push(7);
        let mut rest = out.as_slice();
        assert_eq!(take(&mut rest), Ok(v));
        assert_eq!(rest, [7]);
    }
    let mut near = Vec::new();
    put3(&mut near, [1000, 64, -1000]);
    assert_eq!(near.len(), if WIDE { 6 } else { 12 });
}

#[test]
fn fixed_places_can_be_read_by_index() {
    let mut table = Vec::new();
    let rows = [[1, -2, 3], [Coord::MAX, 0, Coord::MIN]];
    rows.into_iter().for_each(|p| put_fixed(&mut table, p));
    assert_eq!(table.len(), 6 * LEN);
    assert_eq!(fixed_at(&table, 3 * LEN), Some(rows[1]));
    assert_eq!(fixed_at(&table, 3 * LEN + 1), None);
    assert_eq!(fixed_at(&table, usize::MAX), None);
}

#[test]
fn broken_bytes_are_refused_without_moving() {
    let mut wrong: Vec<&[u8]> = vec![&[], &[0x80]];
    if WIDE {
        wrong.extend([&[0x80, 0][..], &[0xff; 11]]);
    }
    for bytes in wrong {
        let mut rest = bytes;
        assert!(take(&mut rest).is_err());
        assert_eq!(rest, bytes);
    }
    let mut rest: &[u8] = &[2, 2];
    assert!(take3(&mut rest).is_err());
    assert_eq!(rest.len(), 2);
}

#[test]
fn far_apart_points_saturate_instead_of_wrapping() {
    assert_eq!(delta(5, 9), -4);
    assert_eq!(delta(Coord::MAX, Coord::MIN), i32::MAX);
    assert_eq!(delta(Coord::MIN, Coord::MAX), i32::MIN);
    let (low, high) = ([Coord::MIN; 3], [Coord::MAX; 3]);
    assert!(dist_sq(low, high) > dist_sq([0; 3], [coord(1000); 3]));
    assert_eq!(dist_sq([1, 2, 3], [4, 6, 3]), 25);
    assert_eq!(shift([10, 20, 30], [-1, 0, 1]), [9, 20, 31]);
}

#[test]
fn floor_refuses_what_cannot_be_a_place() {
    assert_eq!(floor(-0.5), Some(-1));
    assert_eq!(floor(HORIZONTAL_LIMIT as f64), from_i64(HORIZONTAL_LIMIT));
    for bad in [f64::NAN, f64::INFINITY, 1e30, HORIZONTAL_LIMIT as f64 + 1.0] {
        assert_eq!(floor(bad), None);
    }
}
