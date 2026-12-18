//! 零散矿点（region-ore-tables.md 第 2 节）：每个 16 × 16 的柱状范围、每个深度带固定个数，
//! 位置只由种子、柱坐标和序号决定，每点一块痕量矿，不随机掉落。
//!
//! 点避开洞穴并落在地表下至少 6 格，同一柱同一深度带内互不重合。矿体或矿根恰好占住
//! 的格子不会被覆盖，所以极少数点会被矿床吞掉，个数以 [`ScatterStage::points`] 为准。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3};
use crate::palette::{BlockId, Palette};

/// 一个深度带：高度范围、每柱点数和出的痕量矿（在 `Palette::ore` 里的序号，轮换列表）。
#[derive(Clone, Debug)]
pub struct Band {
    pub y_min: i64,
    pub y_max: i64,
    pub per_column: usize,
    pub ores: Vec<usize>,
}

/// 地表以下至少留这么多格，露头和地表层保持完整。
const MIN_COVER: i64 = 6;
/// 每个点最多试这么多次位置。
const TRIES: u64 = 24;

#[derive(Clone, Debug)]
pub struct ScatterStage {
    pub bands: Vec<Band>,
    pub cave: CaveStage,
}

impl Default for ScatterStage {
    fn default() -> Self {
        ScatterStage {
            // 浅层少、中层多、深层居中；痕量矿在三层里轮换，中层两种交替出现。
            bands: vec![
                Band {
                    y_min: 40,
                    y_max: 79,
                    per_column: 2,
                    ores: vec![4],
                },
                Band {
                    y_min: 16,
                    y_max: 39,
                    per_column: 4,
                    ores: vec![5, 6],
                },
                Band {
                    y_min: 5,
                    y_max: 15,
                    per_column: 3,
                    ores: vec![7],
                },
            ],
            cave: CaveStage::default(),
        }
    }
}

impl ScatterStage {
    /// 柱 (`cx`, `cz`)（区块柱坐标）在第 `band` 个深度带的矿点，按序号排列。
    pub fn points(
        &self,
        ctx: &GenCtx,
        band: usize,
        cx: i64,
        cz: i64,
    ) -> Vec<(i64, i64, i64, BlockId)> {
        let b = &self.bands[band];
        let mut out: Vec<(i64, i64, i64, BlockId)> = Vec::new();
        for i in 0..b.per_column {
            let ore = ctx.palette.ore[b.ores[i % b.ores.len()]];
            for t in 0..TRIES {
                let key = ((band as i64) << 32) | ((i as i64) << 8) | t as i64;
                let h = hash3(ctx.seed, 0x701, cx, key, cz);
                let x = cx * SIZE + below(h, SIZE as u64) as i64;
                let z = cz * SIZE + below(h.rotate_left(20), SIZE as u64) as i64;
                let span = (b.y_max - b.y_min + 1) as u64;
                let y = b.y_min + below(h.rotate_left(32), span) as i64;
                let ground = ctx.height.surface(ctx.seed, x, z);
                if y > ground - MIN_COVER
                    || self.cave.is_cave(ctx.seed, x, y, z)
                    || out.iter().any(|p| (p.0, p.1, p.2) == (x, y, z))
                {
                    continue;
                }
                out.push((x, y, z, ore));
                break;
            }
        }
        out
    }
}

impl Stage for ScatterStage {
    fn name(&self) -> &'static str {
        "scatter"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let (cx, cz) = (ox.div_euclid(SIZE), oz.div_euclid(SIZE));
        let stone: &Palette = ctx.palette;
        for (i, b) in self.bands.iter().enumerate() {
            if b.y_max < oy || b.y_min >= oy + SIZE {
                continue;
            }
            for (x, y, z, ore) in self.points(ctx, i, cx, cz) {
                if chunk.get(x, y, z).is_some_and(|c| stone.is_rock(c)) {
                    chunk.set(x, y, z, ore);
                }
            }
        }
    }
}
