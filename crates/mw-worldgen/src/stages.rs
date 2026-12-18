//! 基础地形阶段与矿床阶段。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::ores::MAX_RADIUS;
use crate::terrain::SEA_LEVEL;

/// 雪线：高于此处的地表覆盖雪。
const SNOW_LINE: i64 = 118;

/// 基岩、岩层、填充层、地表层和海平面以下的水。
pub struct TerrainStage;

impl Stage for TerrainStage {
    fn name(&self) -> &'static str {
        "terrain"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let h = ctx.height.surface(ctx.seed, x, z);
                let (mut top, filler) = ctx.climate.biome(ctx.seed, x, z).ground(p);
                let beach = h <= SEA_LEVEL + 1;
                if beach {
                    top = p.sand;
                } else if h >= SNOW_LINE {
                    top = p.snow;
                }
                for y in oy..oy + SIZE {
                    let b = match y {
                        _ if y < 0 => p.bedrock,
                        0 => p.bedrock,
                        _ if y < h - 3 => p.stone,
                        _ if y < h => {
                            if beach {
                                p.sand
                            } else {
                                filler
                            }
                        }
                        _ if y == h => top,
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
                        if chunk.get(x, y, z) == Some(ctx.palette.stone) || b == kinds[d.kind].root
                        {
                            chunk.set(x, y, z, b);
                        }
                    }
                }
            }
            for (x, z) in d.outcrop_columns(ctx.seed, ctx.height) {
                let y = ctx.height.surface(ctx.seed, x, z);
                chunk.set(x, y, z, kinds[d.kind].main.0);
            }
        }
    }
}
