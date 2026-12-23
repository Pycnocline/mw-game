//! 地表装饰与深层地质：只摆在合适的地方，分布稳定。
mod common;
use common::make;
use mw_world::{coord, BlockPos, ChunkPos, ChunkSource};

fn scan(seed: i64, mut f: impl FnMut(BlockPos, mw_world::BlockId)) {
    let g = make(seed);
    for cz in -6..6 {
        for cx in -6..6 {
            for cy in 0..=7 {
                let pos = ChunkPos::new(cx, cy, cz);
                let c = g.generate(pos);
                for (local, b) in c.iter() {
                    let o = pos.origin();
                    f(
                        BlockPos::new(
                            o.x + coord(i32::from(local.x)),
                            o.y + coord(i32::from(local.y)),
                            o.z + coord(i32::from(local.z)),
                        ),
                        b,
                    );
                }
            }
        }
    }
}

#[test]
fn flora_sits_on_ground_and_is_sparse() {
    let g = make(5);
    let (mut flora, mut surface) = (0usize, 0usize);
    // 各地貌带的地表方块都算地表。
    let surfaces: Vec<_> = mw_worldgen::land::SURFACE_NAMES
        .iter()
        .enumerate()
        .map(|(i, _)| g.palette.land.surface_at(i))
        .collect();
    scan(5, |at, b| {
        if g.palette.decor.is_flora(b) {
            flora += 1;
            let below = g.generate(BlockPos::new(at.x, at.y - 1, at.z).chunk());
            let under = below.get(BlockPos::new(at.x, at.y - 1, at.z).local());
            assert_ne!(under, g.palette.air, "floating plant at {at:?}");
        }
        if b == g.palette.grass || surfaces.contains(&b) {
            surface += 1;
        }
    });
    assert!(flora > 100, "too few plants: {flora}");
    assert!(flora < surface * 2, "plants should stay sparse");
}

#[test]
fn deep_rock_only_lies_below_the_stone() {
    let g = make(5);
    let (mut deep, mut high) = (0usize, 0usize);
    scan(5, |at, b| {
        if b == g.palette.decor.deep_stone {
            deep += 1;
            if at.y > 30 {
                high += 1;
            }
        }
    });
    assert!(deep > 1000, "deep rock missing: {deep}");
    assert_eq!(high, 0, "deep rock above its band");
}

#[test]
fn decoration_is_deterministic() {
    let (a, b) = (make(9), make(9));
    for cz in -2..2 {
        for cx in -2..2 {
            let p = ChunkPos::new(cx, 4, cz);
            assert_eq!(a.generate(p), b.generate(p));
        }
    }
}
