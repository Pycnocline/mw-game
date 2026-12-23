//! `v2` 高热域局域熔岩湖判定与域界冷却玄武岩过渡壳。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xE80..=0xE81`），纯整数运算。
//! 与 `v1` 的 `lava.rs`（`LAKE_TOP = 14`）完全隔离。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_mask::CaveMask;
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use mw_world::BlockId;

const VER: u32 = 2;
const CELL: i64 = 64;
const HYDRO_LIMIT: i16 = 45;
const GATE_PCT: u64 = 35;
const MIN_LVL: i64 = 4;

/// 局域熔岩湖门控盐值（高热域内约 35%）。
pub const SALT_LAVA_GATE: u32 = 0xE80;
/// 局域熔岩液面盐值（默认 `4..=8`）。
pub const SALT_LAVA_LEVEL: u32 = 0xE81;

/// `v2` 局域熔岩规则参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LavaV2Config {
    /// 允许局域熔岩湖的最低热场强度（默认 `55`）。
    pub heat_threshold: i16,
    /// 局域熔岩湖最高液面（默认 `8`，释放 `y = 9..=26` 空间）。
    pub basin_max_y: i64,
    /// 熔岩管道内沟槽相对步行岩架的下凹格数（默认 `2`）。
    pub trough_recess: i64,
}

impl Default for LavaV2Config {
    fn default() -> Self {
        Self {
            heat_threshold: 55,
            basin_max_y: 8,
            trough_recess: 2,
        }
    }
}

/// 判定世界列 `(x, z)` 是否允许生成局域熔岩湖；允许时返回该格网液面高度。
pub fn column_eligible(seed: i64, cfg: LavaV2Config, x: i64, z: i64) -> Option<i64> {
    let zone = ZoneParams::sample(seed, x, z);
    if zone.heat < cfg.heat_threshold || zone.hydro >= HYDRO_LIMIT {
        return None;
    }
    let (gx, gz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    if below(hash2_versioned(VER, seed, SALT_LAVA_GATE, gx, gz), 100) >= GATE_PCT {
        return None;
    }
    let lo = MIN_LVL.min(cfg.basin_max_y);
    let span = (cfg.basin_max_y.max(lo) - lo + 1) as u64;
    let lvl = hash2_versioned(VER, seed, SALT_LAVA_LEVEL, gx, gz);
    Some(lo + below(lvl, span) as i64)
}

fn water_adj(c: &dyn ChunkAccess, x: i64, y: i64, z: i64, water: BlockId) -> bool {
    [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ]
    .iter()
    .any(|&(dx, dy, dz)| c.get(x + dx, y + dy, z + dz) == Some(water))
}

/// 在单个区块上执行 `v2` 局域熔岩填充与域界 `cooled_basalt` 过渡壳保护。
pub fn fill_local_lava(
    ctx: &GenCtx,
    cfg: LavaV2Config,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    if oy > cfg.basin_max_y {
        return;
    }
    let p = ctx.palette;
    let skip = CaveMask::FLAG_FLOODED | CaveMask::FLAG_LINED | CaveMask::FLAG_PROTECT;
    let max_y = (oy + SIZE - 1).min(cfg.basin_max_y);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let Some(level) = column_eligible(ctx.seed, cfg, x, z) else {
                continue;
            };
            let (y0, top) = (oy.max(1), max_y.min(level));
            if y0 > top {
                continue;
            }
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| column_eligible(ctx.seed, cfg, x + dx, z + dz).is_none());
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in y0..=top {
                let ly = (y - oy) as usize;
                if mask.flags(lx, ly, lz) & skip != 0
                    || mask.kind(lx, ly, lz) == crate::cave_mask::CaveKind::A6BasaltTube
                    || chunk.get(x, y, z) != Some(p.air)
                {
                    continue;
                }
                if edge || water_adj(chunk, x, y, z, p.water) {
                    chunk.set(x, y, z, p.lava.basalt);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_LINED);
                } else {
                    chunk.set(x, y, z, p.lava.source);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_LAVA);
                }
            }
        }
    }
}
