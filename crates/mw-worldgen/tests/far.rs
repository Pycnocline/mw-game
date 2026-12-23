//! 离原点最远的地方也能生成：结果可重复、不溢出，地形和原点附近是同一种地形。
mod common;
use common::make;
use mw_world::{ChunkPos, ChunkSource, Coord, HORIZONTAL_LIMIT};
use mw_worldgen::{digest, WorldGen};
use std::collections::HashSet;

/// 贴着边界与 32 位两侧的区块坐标，x、z 取不同正负。
fn places() -> Vec<(Coord, Coord)> {
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / 16 - 40;
    let mut far = vec![edge];
    let past = (1i64 << 27) + 256;
    if let Some(past) = Coord::try_from(past).ok().filter(|&p| p < edge) {
        far.extend([past, past - 512]);
    }
    far.into_iter()
        .flat_map(|v| [(v, -v), (-v, 3), (-7, v)])
        .collect()
}

/// 一大片地方的地表高度：平均、最低、最高，以及相邻两列最多差多少。
fn ground(g: &WorldGen, (cx, cz): (Coord, Coord)) -> [i64; 4] {
    let at = |i: i64, j: i64| {
        let (x, z) = (i64::from(cx) * 16 + i, i64::from(cz) * 16 + j);
        g.height.surface(g.seed, x, z)
    };
    let spots = (0..96).flat_map(|i| (0..96).map(move |j| (i * 61, j * 61)));
    let (mut sum, mut low, mut high, mut step) = (0, i64::MAX, i64::MIN, 0);
    for (i, j) in spots {
        let y = at(i, j);
        (sum, low, high) = (sum + y, low.min(y), high.max(y));
        step = step
            .max((at(i + 1, j) - y).abs())
            .max((at(i, j + 1) - y).abs());
    }
    [sum / (96 * 96), low, high, step]
}

#[test]
fn the_edge_of_the_world_generates_the_same_blocks_every_time() {
    for (x, z) in places() {
        for y in [0, 3, 4] {
            let at = ChunkPos::new(x, y, z);
            assert_eq!(
                digest(&make(5).generate(at)),
                digest(&make(5).generate(at)),
                "{at:?}"
            );
        }
    }
}

#[test]
fn far_ground_is_the_same_kind_of_ground_as_near_the_origin() {
    let g = make(5);
    let near = ground(&g, (0, 0));
    let mut seen = HashSet::from([near]);
    for at in places() {
        let far = ground(&g, at);
        let close = |k: usize, by: i64| (far[k] - near[k]).abs() <= by;
        let alike = close(0, 12) && close(1, 12) && close(2, 45) && far[3] <= near[3] + 6;
        assert!(
            alike,
            "{at:?}：远处 {far:?}，近处 {near:?}（平均、最低、最高、坡度）"
        );
        assert!(seen.insert(far), "{at:?} 和别处一模一样");
    }
}
