//! 地标岩：巨石、石针、石拱（[`crate::late_terrain`] 的一部分）。
//!
//! 世界按 `CELL` 格分块，每块至多一个锚点，位置与种类由种子和块坐标决定；每个区块把周围能碰到它的
//! 锚点都算一遍，所以跨区块的形体前后一致。只在台地与峡谷出现（[`landmark_allowed`]），不可开采。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::GenCtx;
use crate::hash::{below, hash2};
use crate::late_terrain::LateBlocks;
use crate::terrain::SEA_LEVEL;
use crate::world_terrain_generation_later::{landmark_allowed, Landmark};

const CELL: i64 = 64;
/// 暂定（待平衡）：每块出现锚点的千分点；形体最远伸出锚点 3 格。
const ANCHOR_PERMILLE: u64 = 220;
const REACH: i64 = 3;
/// 暂定：台地指地表高出海平面 20 格以上的开阔地（干草原、草原、砾滩，少树，形体不被林冠占格）；峡谷指赤砂带。
const MESA_RISE: i64 = 20;

fn is_mesa(biome: Biome, h: i64) -> bool {
    matches!(biome, Biome::Scrub | Biome::Meadow | Biome::GravelFlat) && h >= SEA_LEVEL + MESA_RISE
}

fn kind(roll: u64) -> Landmark {
    match roll {
        0 => Landmark::Boulder,
        1 => Landmark::Spire,
        _ => Landmark::Arch,
    }
}

/// 以锚点为原点（地表格 y = h）的形体：返回相对偏移 (dx, dy, dz)，dy ≥ 1。
pub fn shape(k: Landmark, roll: u64) -> Vec<(i64, i64, i64)> {
    let mut out = Vec::new();
    match k {
        Landmark::Boulder => {
            for (dx, dy, dz) in itertools(-2..=2, 0..=3, -2..=2) {
                if dx * dx + dz * dz + (dy - 1) * (dy - 1) <= 5 && dy >= 1 {
                    out.push((dx, dy, dz));
                }
            }
        }
        Landmark::Spire => {
            let tall = 6 + (roll % 4) as i64;
            for dy in 1..=tall {
                out.push((0, dy, 0));
                if dy <= tall / 2 {
                    out.extend([(1, dy, 0), (-1, dy, 0), (0, dy, 1), (0, dy, -1)]);
                }
            }
        }
        Landmark::Arch => {
            let along_x = roll % 2 == 0;
            let at = |d: i64, dy: i64| if along_x { (d, dy, 0) } else { (0, dy, d) };
            for dy in 1..=4 {
                out.extend([at(-2, dy), at(2, dy)]);
            }
            out.extend((-2..=2).map(|d| at(d, 5)));
        }
    }
    out
}

fn itertools(
    xs: std::ops::RangeInclusive<i64>,
    ys: std::ops::RangeInclusive<i64>,
    zs: std::ops::RangeInclusive<i64>,
) -> Vec<(i64, i64, i64)> {
    let mut v = Vec::new();
    for x in xs {
        for y in ys.clone() {
            for z in zs.clone() {
                v.push((x, y, z));
            }
        }
    }
    v
}

/// 一个地标岩的锚点：地表格坐标、种类与形体随机数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub x: i64,
    pub z: i64,
    /// 锚点所在列的地表高度；形体从其上一格起。
    pub ground: i64,
    pub kind: Landmark,
    pub roll: u64,
}

/// 第 (cx, cz) 块的锚点；这块没有、或环境不合（不在台地与峡谷、在水里）时为 `None`。
pub fn anchor(ctx: &GenCtx, cx: i64, cz: i64) -> Option<Anchor> {
    let h = hash2(ctx.seed, 0xC50, cx, cz);
    if below(h, 1000) >= ANCHOR_PERMILLE {
        return None;
    }
    let x = cx * CELL + 8 + below(h.rotate_left(17), 48) as i64;
    let z = cz * CELL + 8 + below(h.rotate_left(31), 48) as i64;
    let ground = ctx.height.surface(ctx.seed, x, z);
    let biome = ctx.climate.biome(ctx.seed, x, z);
    (ground > SEA_LEVEL && landmark_allowed(is_mesa(biome, ground), biome == Biome::RedSand)).then(
        || Anchor {
            x,
            z,
            ground,
            kind: kind(below(h.rotate_left(5), 3)),
            roll: h >> 40,
        },
    )
}

pub(crate) fn apply(b: &LateBlocks, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    if !(SEA_LEVEL - 8..=SEA_LEVEL + 160).contains(&oy) {
        return;
    }
    for cz in (oz - REACH).div_euclid(CELL)..=(oz + SIZE + REACH).div_euclid(CELL) {
        for cx in (ox - REACH).div_euclid(CELL)..=(ox + SIZE + REACH).div_euclid(CELL) {
            let Some(a) = anchor(ctx, cx, cz) else {
                continue;
            };
            let id = match a.kind {
                Landmark::Boulder => b.boulder,
                Landmark::Spire => b.spire,
                Landmark::Arch => b.arch,
            };
            let cells = shape(a.kind, a.roll);
            for &(dx, dy, dz) in &cells {
                let (x, z) = (a.x + dx, a.z + dz);
                let target = a.ground + dy;
                let local = ctx.height.surface(ctx.seed, x, z);
                // 每列最低的一格往下接到本地地表，坡地上形体不悬空；埋在地里的格跳过。
                let lowest = cells
                    .iter()
                    .filter(|c| c.0 == dx && c.2 == dz)
                    .all(|c| c.1 >= dy);
                let from = if lowest {
                    (local + 1).min(target)
                } else {
                    target
                };
                for y in from.max(local + 1)..=target {
                    if chunk.get(x, y, z) == Some(ctx.palette.air) {
                        chunk.set(x, y, z, id);
                    }
                }
            }
        }
    }
}
