//! 生物在远处和在原点附近走同样的路、掉同样快。

use mw_behavior::{fall, heading_of, steer, Cell, Stride};
use mw_coord::{Coord, HORIZONTAL_LIMIT, WIDE};

/// 从 `(at, at)` 上空掉到平地，再朝一堵墙走 80 步；返回每步的相对脚位，毫米。
fn walk(at: Coord) -> Vec<[Coord; 3]> {
    let cells = move |[x, y, z]: [Coord; 3]| {
        let wall = x - at == 3 && (-2..=2).contains(&(z - at)) && y < 8;
        Some(Cell {
            solid: y < 5 || wall,
            liquid: false,
        })
    };
    let base = at * 1_000;
    let (mut feet, mut vy) = ([base + 500, 9_000, base + 500], 0);
    let east = heading_of(1, 0).unwrap();
    let mut heading = east;
    let stride = Stride {
        half_width_mm: 350,
        length_mm: 100,
        drop: 1,
    };
    let mut path = Vec::new();
    for _ in 0..80 {
        (feet, vy) = fall(&cells, feet, vy, 50);
        if vy == 0 {
            if let Some((next, now)) = steer(&cells, feet, heading, east, stride) {
                (feet, heading) = (next, now);
            }
        }
        path.push([feet[0] - base, feet[1], feet[2] - base]);
    }
    path
}

#[test]
fn far_creatures_walk_like_near_ones() {
    let near = walk(0);
    assert_eq!(near.last().map(|p| p[1]), Some(5_000));
    // 毫米坐标在 32 位下只到约二百万格。
    let edge = if WIDE {
        HORIZONTAL_LIMIT - 64
    } else {
        1_900_000
    };
    let edge = Coord::try_from(edge).unwrap();
    for at in [1_000_000, -1_000_000, edge, -edge] {
        assert_eq!(walk(at), near, "{at}");
    }
}
