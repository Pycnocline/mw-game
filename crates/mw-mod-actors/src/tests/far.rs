//! 离原点很远时，游走、区块归属和存读档要和原点处一样（Issue #2474）。

use super::*;
use crate::save::{load_combined, save_combined};

/// 整区块对齐的偏移（单位：格）。毫米位置与格子坐标同宽，32 位时只到约 ±215 万格。
fn far() -> Vec<Coord> {
    let blocks: &[i64] = if std::mem::size_of::<Coord>() > 4 {
        &[
            2_147_487_744,
            -2_147_487_744,
            99_900_000_000,
            -99_900_000_000,
        ]
    } else {
        &[2_000_000, -2_000_000]
    };
    blocks
        .iter()
        .filter_map(|&b| Coord::try_from(b).ok())
        .collect()
}

/// 一群牛走一分钟后相对 `off` 的位置。
fn walk(off: Coord) -> Vec<[Coord; 3]> {
    let mm = off * 1_000;
    let mut s = state();
    for i in 0..6 {
        spawn(
            &mut s,
            "base:cow",
            [mm + coord(i * 700), 0, mm + coord(i * 300)],
        );
    }
    let c = off.div_euclid(16);
    let loaded = (-8..8)
        .flat_map(|x| {
            (-8..8).map(move |z| ChunkPos {
                x: c + coord(x),
                y: 0,
                z: c + coord(z),
            })
        })
        .collect();
    let op = Op::Advance {
        until_ms: 60_000,
        loaded_regions: loaded,
        sim_regions: None,
    };
    run(&mut s, op).unwrap();
    let back = load_combined(&state(), &save_combined(&s)).unwrap();
    assert_eq!(back.book, s.book);
    s.book
        .active()
        .map(|r| {
            let [x, y, z] = r.pose.pos_mm;
            [x - mm, y, z - mm]
        })
        .collect()
}

#[test]
fn actors_far_away_match_the_origin() {
    let near = walk(0);
    assert_eq!(near.len(), 6);
    for off in far() {
        assert_eq!(walk(off), near, "偏移 {off}");
    }
}
