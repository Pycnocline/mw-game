//! 离原点很远时，一块实地里的爆炸要能照常传开、存读档不变、重跑一致（Issue #2474）。
//!
//! 实心方块的阻力按坐标散列浮动、引信按坐标散列抖动，所以远处的弹坑与原点处
//! 形状略有不同；空气里的波不受影响，逐格比对。

use super::{cube, fire, Land};
use crate::{decode_v1, encode_v1, Pos, STEP_MS};
use mw_runtime::Coord;

fn far() -> impl Iterator<Item = Coord> {
    [
        1_000_000_000_i64,
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ]
    .into_iter()
    .filter_map(|v| Coord::try_from(v).ok())
}

/// 在 `x = z = off` 半空里起爆，半路存读档；返回波到过的强度。
fn trace(off: Coord) -> (Vec<u16>, usize) {
    let mut land = Land::at(off, 32);
    let around = |p: Pos| [p[0] + off, p[1], p[2] + off];
    let sites: Vec<Pos> = cube(3, [-1, 14, -1]).into_iter().map(around).collect();
    land.charge(&sites);
    let mut s = fire(&land, &sites);
    land.step(&mut s, STEP_MS);
    let bytes = encode_v1(&s);
    s = decode_v1(&bytes).unwrap();
    assert_eq!(encode_v1(&s), bytes);
    let wave = s.wave.as_ref().expect("波还在传");
    let felt = cube(17, [-8, 6, -8])
        .into_iter()
        .map(|p| wave.felt(around(p)).map_or(0, |f| f.0))
        .collect();
    (felt, land.run(&mut s, STEP_MS).1)
}

#[test]
fn a_blast_far_away_matches_the_origin() {
    let near = trace(0);
    assert!(near.0.iter().any(|&v| v > 0));
    for off in far() {
        assert_eq!(trace(off), near, "偏移 {off}");
    }
}
