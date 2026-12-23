//! 击退在远处和原点附近推出同样的轨迹。

use mw_combat::step_knockback_body;
use mw_coord::{Coord, HORIZONTAL_LIMIT, WIDE};

fn thrown(at: Coord) -> Vec<([Coord; 3], [i32; 3], bool)> {
    let solid = move |[x, y, _]: [Coord; 3]| Some(y < 5 || x - at == 4);
    let base = at * 1_000;
    let (mut pos, mut vel) = ([base + 500, 5_000, base - 700], [9_000, 5_000, -2_000]);
    let mut path = Vec::new();
    for _ in 0..60 {
        let step = step_knockback_body(pos, vel, 300, 1_800, 50, solid);
        (pos, vel) = (step.0, step.1);
        path.push(([pos[0] - base, pos[1], pos[2] - base], vel, step.2));
    }
    path
}

#[test]
fn far_knockback_matches_the_origin() {
    let near = thrown(0);
    assert!(near.iter().any(|s| !s.2) && near.last().is_some_and(|s| s.2));
    // 毫米坐标在 32 位下只到约二百万格。
    let edge = if WIDE {
        HORIZONTAL_LIMIT - 64
    } else {
        1_900_000
    };
    let edge = Coord::try_from(edge).unwrap();
    for at in [1_000_000, -1_000_000, edge, -edge] {
        assert_eq!(thrown(at), near, "{at}");
    }
}
