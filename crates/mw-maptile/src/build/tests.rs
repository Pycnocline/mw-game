use super::*;
use mw_map::Column;

struct Flat;
impl MapSource for Flat {
    fn column(&self, x: i32, z: i32, _: i32) -> Option<Column> {
        // Only x >= 0 is loaded. Height rises with x.
        (x >= 0).then_some(Column {
            height: 60 + x / 8,
            color: [96, 148, 64],
            water: (z == 3) as u8 * 8,
        })
    }
}

#[test]
fn level0_reads_known_columns_only() {
    let t = build_level0(&Flat, -1, 0, 64);
    assert!(t.is_blank(), "x < 0 is not loaded");
    let t0 = build_level0(&Flat, 0, 0, 64);
    assert_eq!(t0.base, 60);
    assert_eq!(t0.rel[63], 7);
    assert_ne!(t0.color[3 * TILE], t0.color[0], "water tints the cell");
}

#[test]
fn rebuild_is_byte_identical() {
    assert_eq!(
        build_level0(&Flat, 0, 0, 64).encode(),
        build_level0(&Flat, 0, 0, 64).encode()
    );
}

#[test]
fn merge_takes_tallest_and_unknown_stays_unknown() {
    let a = build_level0(&Flat, 0, 0, 64);
    let b = build_level0(&Flat, 1, 0, 64);
    let m = merge(0, 0, 0, [Some(&a), Some(&b), None, None]).unwrap();
    assert_eq!(m.level, 1);
    assert_eq!(m.base + i32::from(m.rel[31]), 60 + 63 / 8);
    assert_eq!(m.base + i32::from(m.rel[32]), 68); // x = 64..65, tallest x = 65: 60 + 65 / 8
    assert_eq!(
        m.color[32 * TILE],
        UNKNOWN,
        "missing south children are unknown"
    );
    assert!(merge(MAX_LEVEL, 0, 0, [None; 4]).is_none());
}
