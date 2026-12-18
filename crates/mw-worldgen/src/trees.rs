//! 树木。起点只由种子和列坐标决定，邻近区块各自写入落在自己范围内的部分。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::terrain::SEA_LEVEL;

/// 冠幅最大半径，区块要检查这么远的邻列。
const REACH: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    pub x: i64,
    pub z: i64,
    pub base_y: i64,
    pub trunk: i64,
}

#[derive(Clone, Debug, Default)]
pub struct TreeStage;

fn candidate(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let biome = ctx.climate.biome(ctx.seed, x, z);
    let h = hash2(ctx.seed, 0x501, x, z);
    if below(h, 1000) >= biome.tree_permille() {
        return None;
    }
    let y = ctx.height.surface(ctx.seed, x, z);
    let gentle = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .all(|(dx, dz)| (ctx.height.surface(ctx.seed, x + dx, z + dz) - y).abs() <= 2);
    (y > SEA_LEVEL + 1 && y < 150 && gentle).then(|| Tree {
        x,
        z,
        base_y: y,
        trunk: 4 + below(h >> 24, 3) as i64,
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
        let p = ctx.palette;
        for z in oz - REACH..oz + SIZE + REACH {
            for x in ox - REACH..ox + SIZE + REACH {
                let Some(t) = tree_at(ctx, x, z) else {
                    continue;
                };
                if t.base_y + t.trunk + 2 < oy || t.base_y - 3 >= oy + SIZE {
                    continue;
                }
                let top = t.base_y + t.trunk;
                for dy in -2..=1i64 {
                    let r = if dy >= 0 { 1 } else { REACH };
                    for dz in -r..=r {
                        for dx in -r..=r {
                            let corner = dx.abs() == r && dz.abs() == r && r == REACH;
                            let (bx, by, bz) = (t.x + dx, top + dy, t.z + dz);
                            if !corner && chunk.get(bx, by, bz) == Some(p.air) {
                                chunk.set(bx, by, bz, p.leaves);
                            }
                        }
                    }
                }
                for y in t.base_y + 1..=top {
                    if chunk
                        .get(t.x, y, t.z)
                        .is_some_and(|b| b == p.air || b == p.leaves)
                    {
                        chunk.set(t.x, y, t.z, p.log);
                    }
                }
            }
        }
    }
}
