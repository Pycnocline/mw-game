//! 规则与不规则形状、嵌套、开洞、门与超限。

mod common;

use common::*;
use mw_enclosure::{check, digest, Limits, Verdict};
use mw_world::AIR;

#[test]
fn box_has_exact_cells_and_digest_verifies() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 5, 4, 3);
    g.put(p(2, 0, 1), MACHINE);
    let f = g.formed(p(0, 0, 0));
    assert_eq!((f.interior.cells(), f.interior.columns()), (60, 15));
    assert_eq!(f.interior.bounds(), Some((p(0, 0, 0), p(4, 3, 2))));
    assert_eq!(digest(&g, &f.interior, classify), Some(f.digest));
    g.put(p(5, 1, 1), DOOR_CLOSED);
    assert_ne!(digest(&g, &f.interior, classify), Some(f.digest));
    g.put(p(5, 1, 1), AIR);
    assert_eq!(digest(&g, &f.interior, classify), None);
}

#[test]
fn irregular_shape_with_step_roof_and_pillar() {
    let mut g = Grid::default();
    // 两个相连的盒子：5x3x5 与其右侧 4x6x2，公共墙开通。
    g.boxed(p(0, 0, 0), 5, 3, 5);
    g.boxed(p(6, 0, 0), 4, 6, 2);
    for y in 0..3 {
        for z in 0..2 {
            g.put(p(5, y, z), AIR);
        }
    }
    g.put(p(2, 1, 2), WALL);
    let f = g.formed(p(0, 0, 0));
    assert_eq!(f.interior.cells(), 75 - 1 + 48 + 6);
    assert_eq!(f.interior, g.formed(p(9, 5, 1)).interior);
    assert_eq!(f.digest, g.formed(p(9, 5, 1)).digest);
}

#[test]
fn nested_rooms_are_separate() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 12, 8, 12);
    g.boxed(p(4, 0, 4), 3, 3, 3);
    assert_eq!(g.formed(p(5, 1, 5)).interior.cells(), 27);
    // 内层连同外壳占 5x4x5，其底面与外层地板重合处多出一层。
    let outer = g.formed(p(0, 0, 0)).interior;
    assert_eq!(outer.cells(), 12 * 8 * 12 - 5 * 4 * 5);
}

#[test]
fn holes_are_reported_at_their_position() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 5, 4, 5);
    g.put(p(5, 1, 2), AIR);
    assert_eq!(g.check(p(0, 0, 0)), Verdict::Leaking(vec![p(5, 1, 2)]));
    g.put(p(5, 1, 2), WALL);
    g.put(p(2, 4, 2), AIR);
    assert_eq!(g.check(p(0, 0, 0)), Verdict::Leaking(vec![p(2, 4, 2)]));
    g.put(p(5, 0, 0), AIR);
    let Verdict::Leaking(gaps) = g.check(p(0, 0, 0)) else {
        panic!("expected leak")
    };
    assert_eq!(gaps, vec![p(2, 4, 2), p(5, 0, 0)]);
}

#[test]
fn door_state_does_not_change_shape() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 4, 3, 4);
    g.put(p(4, 0, 1), DOOR_CLOSED);
    let closed = g.formed(p(0, 0, 0));
    g.put(p(4, 0, 1), DOOR_OPEN);
    assert_eq!(g.formed(p(0, 0, 0)), closed);
    assert_eq!(closed.doors, vec![p(4, 0, 1)]);
}

#[test]
fn limits_unloaded_and_bad_seed() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 30, 4, 10);
    let limits = Limits {
        max_cells: 500,
        ..Limits::default()
    };
    let Verdict::TooLarge(part) = check(&g, classify, p(0, 0, 0), limits) else {
        panic!("expected too large")
    };
    assert!(part.along_x);
    assert_eq!(g.check(p(-1, 0, 0)), Verdict::BadSeed);
    assert_eq!(g.check(p(0, 99, 0)), Verdict::Leaking(vec![p(0, 99, 0)]));
    g.unloaded_x = Some(20);
    assert!(matches!(g.check(p(0, 0, 0)), Verdict::Unloaded(_)));
}
