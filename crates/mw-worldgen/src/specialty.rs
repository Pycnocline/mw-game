//! 地貌带特产（biome-catalog.md）：自然散布的采集点，以及保底留下的补充点。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::terrain::SEA_LEVEL;

/// 每种特产所属的地貌带，下标即特产的稳定编号。
pub const SPECIALTIES: [Biome; 3] = [Biome::RedSand, Biome::SteamForest, Biome::Tundra];

const CELL: i64 = 32;
const PRESENT_PERCENT: u64 = 40;

/// 32 × 32 格内的自然采集点：存在概率、位置只由种子与格坐标决定，且必须落在所属地貌带的陆地上。
pub fn natural_at(ctx: &GenCtx, s: usize, gx: i64, gz: i64) -> Option<(i64, i64)> {
    let salt = 0x600 + s as u32;
    if below(hash2(ctx.seed, salt, gx, gz), 100) >= PRESENT_PERCENT {
        return None;
    }
    let h = hash2(ctx.seed, salt + 0x10, gx, gz);
    let (x, z) = (
        gx * CELL + below(h, CELL as u64) as i64,
        gz * CELL + below(h >> 32, CELL as u64) as i64,
    );
    let ok = ctx.climate.biome(ctx.seed, x, z) == SPECIALTIES[s]
        && ctx.height.surface(ctx.seed, x, z) > SEA_LEVEL;
    ok.then_some((x, z))
}

/// 矩形内（含边界）的自然采集点，按格点顺序。
pub fn natural_sources(
    ctx: &GenCtx,
    s: usize,
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
) -> Vec<(i64, i64)> {
    let mut v = Vec::new();
    for gz in z0.div_euclid(CELL)..=z1.div_euclid(CELL) {
        for gx in x0.div_euclid(CELL)..=x1.div_euclid(CELL) {
            v.extend(
                natural_at(ctx, s, gx, gz)
                    .filter(|(x, z)| (x0..=x1).contains(x) && (z0..=z1).contains(z)),
            );
        }
    }
    v
}

/// 在地表上放置自然特产。
pub struct SpecialtyStage;

impl Stage for SpecialtyStage {
    fn name(&self) -> &'static str {
        "specialty"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy > 240 {
            return;
        }
        for s in 0..SPECIALTIES.len() {
            for (x, z) in natural_sources(ctx, s, ox, oz, ox + SIZE - 1, oz + SIZE - 1) {
                let y = ctx.height.surface(ctx.seed, x, z) + 1;
                if chunk.get(x, y, z) == Some(ctx.palette.air) {
                    chunk.set(x, y, z, ctx.palette.specialty[s]);
                }
            }
        }
    }
}

/// 保底补充点：气候格点处的一小片局部地貌与特产。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Override {
    pub specialty: usize,
    pub x: i64,
    pub z: i64,
}

const DISC: i64 = 4;

/// 只改格点周围半径 4 的地表层和其上的特产，不改噪声输入，邻近格点不受影响。
pub struct GuaranteeStage {
    pub overrides: Vec<Override>,
}

impl Stage for GuaranteeStage {
    fn name(&self) -> &'static str {
        "guarantee"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy > 240 {
            return;
        }
        for o in self.overrides.iter().filter(|o| {
            o.x + DISC >= ox && o.x - DISC < ox + SIZE && o.z + DISC >= oz && o.z - DISC < oz + SIZE
        }) {
            let ground = SPECIALTIES[o.specialty].ground(ctx.palette).0;
            for z in o.z - DISC..=o.z + DISC {
                for x in o.x - DISC..=o.x + DISC {
                    let (dx, dz) = (x - o.x, z - o.z);
                    let y = ctx.height.surface(ctx.seed, x, z);
                    if dx * dx + dz * dz > DISC * DISC
                        || y <= SEA_LEVEL
                        || chunk.get(x, y, z).is_none_or(|b| ctx.palette.is_rock(b))
                    {
                        continue;
                    }
                    chunk.set(x, y, z, ground);
                    if dx.abs() + dz.abs() <= 1 && chunk.get(x, y + 1, z) == Some(ctx.palette.air) {
                        chunk.set(x, y + 1, z, ctx.palette.specialty[o.specialty]);
                    }
                }
            }
        }
    }
}
