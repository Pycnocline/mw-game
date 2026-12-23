//! 微型道路叙事点（Micro-Waymarkers）：低占用（`3×3`–`5×5`）地表环境填充。
//!
//! 可在出生保护圈（`r < 136`）外缘与荒野生成，绝不侵入出生核心（`r < 16`）或大幅挖改地形。

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::plan::ExclusionSet;
use crate::sieve::{dist_sq_i128, PlannedSite};
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 微点单元边长（格）。
pub const WAYMARKER_CELL: i64 = 64;
/// 微点出现千分率。
const WAYMARKER_PERMILLE: u64 = 320;
/// 散列盐值。
const WAYMARKER_SALT: u32 = 0x574D_0000;
/// 距出生中心最小净空半径（格）。
const SPAWN_CORE_CLEAR: i64 = 16;

/// 四类微型道路叙事点。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaymarkerKind {
    /// 倒塌石碑。
    FallenStele,
    /// 熄灭猎人营火圈（配 `stool` 与 `shroom_brown`）。
    HunterCampfire,
    /// 独柱吊灯驿牌（`lantern_hanging`）。
    LanternPost,
    /// 风化伐木桩。
    WeatheredStump,
}

/// 单个经确定性筛选的道路微点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waymarker {
    /// 微点类别。
    pub kind: WaymarkerKind,
    /// 地表锚点 `[x, y, z]`。
    pub anchor: [i64; 3],
}

/// 判断 `(wx, wz)` 是否落在任意存活站点预留盒或保留区/出生核心内。
fn blocked(wx: i64, wz: i64, ex: &ExclusionSet, sites: &[PlannedSite]) -> bool {
    let [x0, z0, x1, z1] = [wx - 3, wz - 3, wx + 3, wz + 3];
    if let Some([sx, sz]) = ex.spawn_xz {
        let cx = sx.clamp(x0, x1);
        let cz = sz.clamp(z0, z1);
        if dist_sq_i128([sx, sz], [cx, cz]) <= i128::from(SPAWN_CORE_CLEAR).pow(2) {
            return true;
        }
    }
    for o in &ex.overrides {
        if x0 <= o.x + 12 && x1 >= o.x - 12 && z0 <= o.z + 12 && z1 >= o.z - 12 {
            return true;
        }
    }
    for &[rx0, rz0, rx1, rz1] in &ex.reserved_rects {
        if x0 <= rx0.max(rx1) && x1 >= rx0.min(rx1) && z0 <= rz0.max(rz1) && z1 >= rz0.min(rz1) {
            return true;
        }
    }
    sites.iter().any(|s| {
        let p = s.padded_xz;
        x0 <= p[2] && x1 >= p[0] && z0 <= p[3] && z1 >= p[1]
    })
}

/// 计算微点单元 `(cx, cz)` 的确定性微点；若落入水域、出生核心或站址预留区则返回 `None`。
pub fn waymarker_in_cell(
    seed: i64,
    cx: i64,
    cz: i64,
    height: &dyn HeightSource,
    _climate: &dyn ClimateSource,
    ex: &ExclusionSet,
    sites: &[PlannedSite],
) -> Option<Waymarker> {
    if below(hash3_versioned(1, seed, WAYMARKER_SALT, cx, 0, cz), 1000) >= WAYMARKER_PERMILLE {
        return None;
    }
    let ox = 10 + below(hash3_versioned(1, seed, WAYMARKER_SALT + 1, cx, 0, cz), 44) as i64;
    let oz = 10 + below(hash3_versioned(1, seed, WAYMARKER_SALT + 2, cx, 0, cz), 44) as i64;
    let wx = cx.checked_mul(WAYMARKER_CELL)?.checked_add(ox)?;
    let wz = cz.checked_mul(WAYMARKER_CELL)?.checked_add(oz)?;
    if blocked(wx, wz, ex, sites) {
        return None;
    }
    let y = height.surface(seed, wx, wz);
    if !(SEA_LEVEL + 1..=230).contains(&y) {
        return None;
    }
    let kind = match below(hash3_versioned(1, seed, WAYMARKER_SALT + 3, cx, 0, cz), 4) {
        0 => WaymarkerKind::FallenStele,
        1 => WaymarkerKind::HunterCampfire,
        2 => WaymarkerKind::LanternPost,
        _ => WaymarkerKind::WeatheredStump,
    };
    Some(Waymarker {
        kind,
        anchor: [wx, y, wz],
    })
}

/// 生成微型道路叙事点的轻量表面操作（绝不挖改地形）。
pub fn build_waymarker_ops(marker: Waymarker, p: &BlockPalette) -> Vec<ChunkOp> {
    let [ax, ay, az] = marker.anchor;
    let hm = &p.huts;
    let mut ops = Vec::new();
    let mut put = |dx: i64, dy: i64, dz: i64, block| {
        let wy = ay + dy;
        if (1..255).contains(&wy) {
            ops.push(ChunkOp {
                pass: Pass::Fixtures,
                world: [ax + dx, wy, az + dz],
                block,
            });
        }
    };
    match marker.kind {
        WaymarkerKind::FallenStele => {
            put(0, 1, 0, p.cobble);
            put(0, 2, 0, hm.stone_slab);
            put(1, 1, 0, p.stone);
            put(2, 1, 0, p.cobble);
        }
        WaymarkerKind::HunterCampfire => {
            put(0, 1, 0, p.cobble);
            put(1, 1, 0, hm.stool);
            put(-1, 1, 1, hm.shroom_brown);
            put(0, 1, -1, p.env.moss_stone);
        }
        WaymarkerKind::LanternPost => {
            put(0, 1, 0, p.fence);
            put(0, 2, 0, p.fence);
            put(0, 3, 0, p.fence);
            put(1, 3, 0, p.fence);
            put(1, 2, 0, hm.lantern_hanging);
        }
        WaymarkerKind::WeatheredStump => {
            put(0, 1, 0, hm.log);
            put(1, 1, 0, hm.plank_slab);
            put(-1, 1, 0, hm.shroom_brown);
        }
    }
    ops
}
