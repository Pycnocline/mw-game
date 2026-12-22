//! 格子、尺寸检查和重力范围的规则。
use mw_ring::{Cell, Flat, GravityField, RingShape, ShapeError, SKIN_LAYERS};

fn cell(u: i32, h: i32, s: i32) -> Cell {
    Cell { u, h, s }
}

/// 甲板宽 21.15 格，每块只有前 21 列整格可用；外甲板从第 40 列开始。
#[test]
fn only_whole_deck_columns_are_buildable() {
    let ring = RingShape::standard();
    let columns: Vec<i32> = (0..80).filter(|&s| ring.buildable(cell(0, 0, s))).collect();
    let expected: Vec<i32> = (0..21).chain(40..61).collect();
    assert_eq!(columns, expected);
    assert!(ring.buildable(cell(0, 0, 80)) && ring.buildable(cell(-1, 0, -40)));
}

#[test]
fn skeleton_below_the_skin_cannot_be_dug() {
    let ring = RingShape::standard();
    assert!(ring.buildable(cell(3, -SKIN_LAYERS, 5)));
    assert!(!ring.buildable(cell(3, -SKIN_LAYERS - 1, 5)));
}

#[test]
fn cells_wrap_both_ways() {
    let ring = RingShape::standard();
    assert_eq!(ring.normalize(cell(-1, 4, -1)), cell(479, 4, 79));
    assert_eq!(ring.normalize(cell(480, -2, 160)), cell(0, -2, 0));
    let at = |u, h, s| ring.cell_at(Flat { u, h, s });
    assert_eq!(at(-0.5, -0.5, 80.5), cell(479, -1, 0));
    assert_eq!(at(480.0 * 3.0 + 7.9, 2.0, 41.2), cell(7, 2, 41));
}

#[test]
fn delta_takes_the_short_way_round() {
    let ring = RingShape::standard();
    let a = Flat {
        u: 479.0,
        h: 0.0,
        s: 79.0,
    };
    let b = Flat {
        u: 1.0,
        h: 3.0,
        s: 1.0,
    };
    assert_eq!(
        ring.delta(a, b),
        Flat {
            u: 2.0,
            h: 3.0,
            s: 2.0
        }
    );
    assert_eq!(
        ring.delta(b, a),
        Flat {
            u: -2.0,
            h: -3.0,
            s: -2.0
        }
    );
}

#[test]
fn unusable_sizes_are_refused() {
    let err = |a, b, r| RingShape::new(a, b, r).unwrap_err();
    assert_eq!(err(470, 80, 6.0), ShapeError::Misaligned);
    assert_eq!(err(480, 72, 6.0), ShapeError::Misaligned);
    assert_eq!(err(0, 80, 6.0), ShapeError::Misaligned);
    assert_eq!(err(288, 80, 6.0), ShapeError::TooSmall);
    assert_eq!(err(480, 80, 3.0), ShapeError::ThinRim);
    assert_eq!(err(480, 80, f64::NAN), ShapeError::ThinRim);
    assert_eq!(err(480, 80, 8.0), ShapeError::NoDeck);
}

/// 进入和离开的高度错开，在两者之间晃动不会来回翻。
#[test]
fn gravity_does_not_flicker_at_the_border() {
    let mut field = GravityField::default();
    assert!(!field.update(15.0) && !field.inside());
    assert!(field.update(11.9) && field.inside());
    for h in [12.1, 15.9, 11.0, 15.9] {
        assert!(!field.update(h) && field.inside());
    }
    assert!(field.update(16.0) && !field.inside());
    assert!(!field.update(12.0) && !field.inside());
}
