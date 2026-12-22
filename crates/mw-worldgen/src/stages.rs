//! 基础地形阶段与矿床阶段。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::lattice::Layer;
use crate::ores::MAX_RADIUS;
use crate::strata::{soil, Strata};
use crate::terrain::SEA_LEVEL;
use mw_world::BlockId;

/// 雪线：高于此处的地表覆盖雪。
const SNOW_LINE: i64 = 118;

/// 深层岩的平均顶面高度，边界按列抖动 ±2 格。
const DEEP_Y: i64 = 24;

/// 黏土斑块的噪声层。
fn clay_field() -> Layer {
    Layer::new(0x810, 20, 100)
}

/// 一列的地表：高度、生态和最上两种方块。
struct Column {
    h: i64,
    biome: Biome,
    beach: bool,
    clay: bool,
    top: BlockId,
    filler: BlockId,
}

fn column(ctx: &GenCtx, clay_field: &Layer, x: i64, z: i64) -> Column {
    let p = ctx.palette;
    let h = ctx.height.surface(ctx.seed, x, z);
    let biome = ctx.climate.biome(ctx.seed, x, z);
    let beach = h <= SEA_LEVEL + 1;
    let (mut top, filler) = biome.ground(p);
    let (silty_top, filler) = soil(biome, beach, top, filler, p);
    top = silty_top;
    // 浅水底的黏土斑块：连同下面三层。
    let clay = (SEA_LEVEL - 6..SEA_LEVEL).contains(&h) && clay_field.sample(ctx.seed, x, z) > 30;
    if clay {
        top = p.decor.clay;
    } else if beach && biome != Biome::Wetland {
        top = p.sand;
    } else if h >= SNOW_LINE {
        top = p.snow;
    }
    Column {
        h,
        biome,
        beach,
        clay,
        top,
        filler,
    }
}

/// 从高处往下看到的第一层：返回 `(y, 方块)`，水面和冰面算在内，树木和植物不算。
/// 和 [`TerrainStage`] 用同一套规则，远景之类不必生成区块就能取到。
pub fn top_of_column(ctx: &GenCtx, x: i64, z: i64) -> (i64, BlockId) {
    let c = column(ctx, &clay_field(), x, z);
    if c.h >= SEA_LEVEL {
        (c.h, c.top)
    } else if c.biome == Biome::Tundra {
        (SEA_LEVEL, ctx.palette.decor.ice)
    } else {
        (SEA_LEVEL, ctx.palette.water)
    }
}

/// 这一列水底的地面：最高实心方块的 y 和它是什么。
pub fn bed_of_column(ctx: &GenCtx, x: i64, z: i64) -> (i64, BlockId) {
    let c = column(ctx, &clay_field(), x, z);
    (c.h, c.top)
}

/// 基岩、岩层、填充层、地表层和海平面以下的水。
pub struct TerrainStage;

impl Stage for TerrainStage {
    fn name(&self) -> &'static str {
        "terrain"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        let clay_field = clay_field();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let Column {
                    h,
                    biome,
                    beach,
                    clay,
                    top,
                    filler,
                } = column(ctx, &clay_field, x, z);
                let strata = Strata::column(ctx, biome, x, z);
                let deep = DEEP_Y - 2 + below(hash2(ctx.seed, 0x801, x, z), 5) as i64;
                let frozen = biome == Biome::Tundra && h < SEA_LEVEL;
                for y in oy..oy + SIZE {
                    let b = match y {
                        _ if y < 0 => p.bedrock,
                        0 => p.bedrock,
                        _ if y < h - 3 && y < deep => p.decor.deep_stone,
                        _ if y < h - 3 => strata.rock(h - 3 - y, p.stone, p),
                        _ if y < h => {
                            if clay {
                                p.decor.clay
                            } else if beach && biome != Biome::Wetland {
                                p.sand
                            } else {
                                filler
                            }
                        }
                        _ if y == h => top,
                        _ if y == SEA_LEVEL && frozen => p.decor.ice,
                        _ if y <= SEA_LEVEL => p.water,
                        _ => continue,
                    };
                    chunk.set(x, y, z, b);
                }
            }
        }
    }
}

/// 矿体只替换岩石；露头替换地表方块。
pub struct OreStage;

impl Stage for OreStage {
    fn name(&self) -> &'static str {
        "ores"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let r = MAX_RADIUS;
        let found = ctx.deposits.anchors_in(
            ctx.seed,
            ctx.height,
            ox - r,
            oz - r,
            ox + SIZE + r,
            oz + SIZE + r,
        );
        let kinds = ctx.deposits.kinds();
        for d in found {
            let rad = kinds[d.kind].radius;
            for y in (oy.max(d.y - rad))..(oy + SIZE).min(d.y + rad + 1) {
                for z in (oz.max(d.z - rad))..(oz + SIZE).min(d.z + rad + 1) {
                    for x in (ox.max(d.x - rad))..(ox + SIZE).min(d.x + rad + 1) {
                        let Some(b) = d.block_at(ctx.seed, kinds, x, y, z) else {
                            continue;
                        };
                        if chunk.get(x, y, z).is_some_and(|c| ctx.palette.is_rock(c))
                            || b == kinds[d.kind].root
                        {
                            chunk.set(x, y, z, b);
                        }
                    }
                }
            }
            let block = d.outcrop_block(kinds);
            for (x, z) in d.columns(ctx.seed, ctx.height, kinds) {
                let y = ctx.height.surface(ctx.seed, x, z);
                chunk.set(x, y, z, block);
            }
        }
    }
}
