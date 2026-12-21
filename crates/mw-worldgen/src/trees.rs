//! 树木。起点只由种子和列坐标决定，邻近区块各自写入落在自己范围内的部分。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::land::Species;
use crate::terrain::SEA_LEVEL;
pub use crate::tree_shapes::Shape;
use crate::tree_shapes::{species, REACH};

/// 各生态 `tree_permille` 的上限：掷点超过它的列不用再查气候。
const MAX_PERMILLE: u64 = 130;

/// 一棵树。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    pub x: i64,
    pub z: i64,
    pub base_y: i64,
    pub trunk: i64,
    pub shape: Shape,
    pub species: Species,
}

/// 树木阶段。
#[derive(Clone, Debug, Default)]
pub struct TreeStage;

fn candidate(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let h = hash2(ctx.seed, 0x501, x, z);
    let roll = below(h, 1000);
    if roll >= MAX_PERMILLE {
        return None;
    }
    let biome = ctx.climate.biome(ctx.seed, x, z);
    if roll >= biome.tree_permille() {
        return None;
    }
    let shape = Shape::of(biome, h);
    let wide = shape.width();
    let y = ctx.height.surface(ctx.seed, x, z);
    let near: &[(i64, i64)] = if wide > 1 {
        &[(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)]
    } else {
        &[(1, 0), (-1, 0), (0, 1), (0, -1)]
    };
    let gentle = near
        .iter()
        .all(|(dx, dz)| (ctx.height.surface(ctx.seed, x + dx, z + dz) - y).abs() <= 2);
    let (min, count) = shape.trunk();
    (y > SEA_LEVEL + 1 && y < 150 && gentle).then(|| Tree {
        x,
        z,
        base_y: y,
        trunk: min + below(h.rotate_left(24), count) as i64,
        shape,
        species: species(biome, h),
    })
}

/// 该列是否有树。相邻两列不同时长树：后者让位。
pub fn tree_at(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let t = candidate(ctx, x, z)?;
    let blocked = [(-1, 0), (0, -1), (-1, -1), (1, -1)]
        .iter()
        .any(|(dx, dz)| candidate(ctx, x + dx, z + dz).is_some());
    (!blocked).then_some(t)
}

impl Stage for TreeStage {
    fn name(&self) -> &'static str {
        "trees"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for z in oz - REACH..oz + SIZE + REACH {
            for x in ox - REACH..ox + SIZE + REACH {
                let Some(t) = tree_at(ctx, x, z) else {
                    continue;
                };
                // 最低的叶层在树干顶下 9 格，最高在顶上 3 格。
                if t.base_y + t.trunk + 3 < oy || t.base_y - 6 >= oy + SIZE {
                    continue;
                }
                grow(ctx, chunk, &t);
            }
        }
    }
}

fn grow(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, t: &Tree) {
    let p = ctx.palette;
    let (log, leaves) = p.land.wood(t.species, (p.log, p.leaves));
    let top = t.base_y + t.trunk;
    let w = t.shape.width();
    for &(dy, r) in t.shape.crown() {
        for dz in -r..r + w {
            for dx in -r..r + w {
                // 离树干（一格或两格见方）的距离，削成圆冠。
                let ex = (-dx).max(dx - (w - 1)).max(0);
                let ez = (-dz).max(dz - (w - 1)).max(0);
                let round = r < 2 || ex * ex + ez * ez <= r * r + r / 2;
                let (bx, by, bz) = (t.x + dx, top + dy, t.z + dz);
                if round && chunk.get(bx, by, bz) == Some(p.air) {
                    chunk.set(bx, by, bz, leaves);
                }
            }
        }
    }
    for dz in 0..w {
        for dx in 0..w {
            // 两格见方的树干往下多长两格，坡地上不悬空。
            let from = t.base_y + 1 - if w > 1 { 2 } else { 0 };
            for y in from..=top {
                let (bx, bz) = (t.x + dx, t.z + dz);
                if chunk
                    .get(bx, y, bz)
                    .is_some_and(|b| b == p.air || b == leaves)
                {
                    chunk.set(bx, y, bz, log);
                }
            }
        }
    }
}
