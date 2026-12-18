#![allow(dead_code)]
use mw_world::{ChunkPos, Registry};
use mw_worldgen::{Palette, WorldGen};

pub fn make(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    WorldGen::standard(seed, palette)
}

/// 跨原点的一批区块，含地表与地下。
pub fn region() -> Vec<ChunkPos> {
    let mut v = Vec::new();
    for cy in 0..=5 {
        for cz in -2..2 {
            for cx in -2..2 {
                v.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    v
}
