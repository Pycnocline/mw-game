//! 槽位 `5c`（A9）：地热烟囱热泉廊道及组合 `DeepChamberPass`（依次调用 A8 与 A9）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xED0..=0xED4`），纯整数运算。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_geode::apply_a8;
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_pipeline::can_carve_at;
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::portals::NoPortals;
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

const VER: u32 = 2;
#[rustfmt::skip]
const DIRS16: [(i64, i64); 16] = [
    (1000, 0), (924, 383), (707, 707), (383, 924), (0, 1000), (-383, 924), (-707, 707), (-924, 383),
    (-1000, 0), (-924, -383), (-707, -707), (-383, -924), (0, -1000), (383, -924), (707, -707), (924, -383),
];

/// A9 热过渡带门控盐值（`heat ∈ [40, 85]`）。
pub const SALT_A9_GATE: u32 = 0xED0;
/// A9 烟囱坐标盐值（`3..=6` 座）。
pub const SALT_A9_VENT_POS: u32 = 0xED1;
/// A9 烟囱高度与底半径盐值。
pub const SALT_A9_VENT_HEIGHT: u32 = 0xED2;
/// A9 同心泉华环扰动盐值。
pub const SALT_A9_SINTER: u32 = 0xED3;
/// A9 深核熔岩发光/蒸汽位盐值。
pub const SALT_A9_CORE: u32 = 0xED4;

/// A9 单座空心矿化锥台烟囱参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalVent {
    /// 相对廊道中心的 `(s, perp)` 坐标。
    pub pos: (i64, i64),
    /// 烟囱高度 `H_v ∈ [6, 14]`。
    pub height: i64,
    /// 底半径 `r_base ∈ [3, 4]`。
    pub r_base: i64,
    /// 孔底深度 `1..=2` 与是否填充熔岩源。
    pub core: (i64, bool),
    /// 泉华围堰高度 `1..=2`。
    pub rim_h: i64,
}

/// A9 地热烟囱热泉廊道参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThermalCorridor {
    /// 中心世界坐标 `(cx, floor_y, cz)`。
    pub center: (i64, i64, i64),
    /// 定点单位方向 `(ux, uz)`（×1000）。
    pub dir: (i64, i64),
    /// 廊道尺寸 `(len 44..=80, half_w 5..=9, height 12..=20)`。
    pub dims: (i64, i64, i64),
    /// 簇立空心烟囱列表（`3..=6` 座）。
    pub vents: Vec<ThermalVent>,
}

impl ThermalCorridor {
    /// 计算世界坐标在廊道轴向与横向上的定点投影 `(s, perp)`。
    pub const fn project(&self, x: i64, z: i64) -> (i64, i64) {
        let (dx, dz, (ux, uz)) = (x - self.center.0, z - self.center.2, self.dir);
        let s = (dx * ux + dz * uz).div_euclid(1000);
        (s, (dx * -uz + dz * ux).div_euclid(1000))
    }

    /// 判定 `(perp, y)` 是否位于外扩 `pad` 格的廊道拱形截面内。
    pub const fn in_arch(&self, perp: i64, y: i64, pad: i64) -> bool {
        let (dy, hw, h) = (y - self.center.1, self.dims.1 + pad, self.dims.2 + pad);
        let py = if dy > 0 { dy } else { 0 };
        dy >= -pad && perp.abs() <= hw && py * py * hw * hw + perp * perp * h * h <= h * h * hw * hw
    }

    /// 判定影响盒（含 4 格热过渡带）是否与指定 AABB 相交。
    pub const fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let (pad, (cx, fy, cz)) = (self.dims.0 / 2 + self.dims.1 + 6, self.center);
        hi.0 >= cx - pad
            && lo.0 <= cx + pad
            && hi.2 >= cz - pad
            && lo.2 <= cz + pad
            && hi.1 >= fy - 5
            && lo.1 <= fy + self.dims.2 + 5
    }
}

/// 若节点为热过渡带 `A9Geothermal`，构造其确定性地热廊道参数。
pub fn thermal_for_node(seed: i64, node: &CaveNode) -> Option<ThermalCorridor> {
    let heat = ZoneParams::sample(seed, node.x, node.z).heat;
    if node.kind != CaveKind::A9Geothermal || !(40..=85).contains(&heat) {
        return None;
    }
    let id = (node.id.rx, node.id.local as i64, node.id.rz);
    let h = |salt| hash3_versioned(VER, seed, salt, id.0, id.1, id.2);
    let (hg, hp, hh) = (h(SALT_A9_GATE), h(SALT_A9_VENT_POS), h(SALT_A9_VENT_HEIGHT));
    let (hs, hc) = (h(SALT_A9_SINTER), h(SALT_A9_CORE));
    let len = 44 + below(hg.rotate_left(8), 37) as i64;
    let hw = (10 + below(hg.rotate_left(16), 9) as i64) / 2;
    let height = 12 + below(hg.rotate_left(24), 9) as i64;
    let span = len - 8;
    let count = (3 + below(hp, 4) as usize).min((span / 17 + 1) as usize);
    let h_span = (14_i64.min(height - 2) - 5).max(1) as u64;
    let vents = (0..count)
        .map(|i| {
            let r_base = 3 + below(hh.rotate_left((i * 7) as u32), 2) as i64;
            let hv = 6 + below(hh.rotate_left((i * 11 + 3) as u32), h_span) as i64;
            let s = -span / 2 + (i as i64 * span) / (count.saturating_sub(1).max(1) as i64);
            let max_p = (hw - r_base - 1).max(0);
            let pj = if max_p > 0 {
                below(hp.rotate_left((i * 13 + 5) as u32), (max_p * 2 + 1) as u64) as i64 - max_p
            } else {
                0
            };
            ThermalVent {
                pos: (s, pj),
                height: hv,
                r_base,
                core: (
                    1 + below(hc.rotate_left((i * 5) as u32), 2) as i64,
                    below(hc.rotate_left((i * 9 + 3) as u32), 100) < 70,
                ),
                rim_h: 1 + below(hs.rotate_left((i * 7) as u32), 2) as i64,
            }
        })
        .collect();
    Some(ThermalCorridor {
        center: (node.x, node.y.clamp(6, 40), node.z),
        dir: DIRS16[below(hg, 16) as usize],
        dims: (len, hw, height),
        vents,
    })
}

fn vent_cell(
    v: &ThermalVent,
    (s, perp, dy): (i64, i64, i64),
    (p, sinter, trav): (&Palette, BlockId, BlockId),
) -> Option<(BlockId, CaveKind, u8)> {
    let (ds, dp) = (s - v.pos.0, perp - v.pos.1);
    let d2 = ds * ds + dp * dp;
    if (0..v.height).contains(&dy) {
        let ro = v.r_base - dy * (v.r_base - 1) / v.height;
        if d2 <= 1 {
            return Some((p.air, CaveKind::A9Geothermal, 0));
        }
        if d2 <= ro * ro {
            return Some((sinter, CaveKind::Solid, CaveMask::FLAG_PROTECT));
        }
    }
    if dy < 0 && dy >= -v.core.0 && d2 <= 1 {
        let b = if v.core.1 { p.lava.source } else { p.air };
        let f = if v.core.1 { CaveMask::FLAG_LAVA } else { 0 };
        return Some((b, CaveKind::A9Geothermal, f));
    }
    let (r, r2, r4) = (v.r_base, v.r_base + 2, v.r_base + 4);
    if d2 > r * r && d2 <= r2 * r2 {
        if dy == 0 {
            return Some((p.water, CaveKind::A9Geothermal, CaveMask::FLAG_FLOODED));
        }
        if dy == -1 {
            return Some((trav, CaveKind::Solid, CaveMask::FLAG_LINED));
        }
    }
    ((0..v.rim_h).contains(&dy) && d2 > r2 * r2 && d2 <= r4 * r4).then_some((
        trav,
        CaveKind::Solid,
        0,
    ))
}

fn apply_corridor(
    ctx: &GenCtx,
    tc: &ThermalCorridor,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (_, fy, _)) = (chunk.origin(), ctx.palette, tc.center);
    let (sinter, trav) = (bl.vent_sinter_or(p), bl.travertine_or(p));
    let (len, hw, height) = tc.dims;
    let (y0, y1) = (oy.max(fy - 5).max(2), (oy + SIZE - 1).min(fy + height + 4));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (s, perp) = tc.project(x, z);
            if s.abs() > len / 2 + 4 || perp.abs() > hw + 4 {
                continue;
            }
            let surf = ctx.height.surface(ctx.seed, x, z);
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in y0..=y1 {
                if !can_carve_at(ctx, &NoPortals, x, y, z, surf) {
                    continue;
                }
                let ly = (y - oy) as usize;
                let inside = s.abs() <= len / 2 && tc.in_arch(perp, y, 0);
                let under =
                    s.abs() <= len / 2 && tc.in_arch(perp, fy, 0) && (fy - 2..fy).contains(&y);
                let locked = mask.flags(lx, ly, lz)
                    & (CaveMask::FLAG_FLOODED | CaveMask::FLAG_LINED | CaveMask::FLAG_PROTECT)
                    != 0;
                if inside || under {
                    let hit = tc
                        .vents
                        .iter()
                        .find_map(|v| vent_cell(v, (s, perp, y - fy), (p, sinter, trav)));
                    if let Some((b, k, f)) = hit {
                        if locked {
                            continue;
                        }
                        chunk.set(x, y, z, b);
                        if k == CaveKind::Solid {
                            mask.set_kind(lx, ly, lz, k);
                        } else {
                            mask.set_kind_if_higher(lx, ly, lz, k);
                        }
                        mask.add_flags(lx, ly, lz, f);
                    } else if inside && !locked {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A9Geothermal);
                        let ok = chunk
                            .get(x, y, z)
                            .is_some_and(|b| b == p.air || p.is_rock(b));
                        if mask.kind(lx, ly, lz) == CaveKind::A9Geothermal && ok {
                            chunk.set(x, y, z, p.air);
                        }
                    }
                } else {
                    let t2 = s.abs() <= len / 2 + 2 && tc.in_arch(perp, y, 2);
                    let t4 = s.abs() <= len / 2 + 4 && tc.in_arch(perp, y, 4);
                    if t4 && !t2 && chunk.get(x, y, z).is_some_and(|b| p.is_rock(b)) {
                        let t3 = s.abs() <= len / 2 + 3 && tc.in_arch(perp, y, 3);
                        let rock = if t3 {
                            p.lava.basalt
                        } else {
                            p.decor.deep_stone
                        };
                        chunk.set(x, y, z, rock);
                    }
                }
            }
        }
    }
}

/// 在单个区块上应用 3×3 邻域内命中的全部 A9 地热烟囱廊道实例。
pub fn apply_a9(ctx: &GenCtx, bl: &CaveBlocksV2, mask: &mut CaveMask, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
    let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
    for rz in cz - 1..=cz + 1 {
        for rx in cx - 1..=cx + 1 {
            for node in region_nodes(ctx.seed, rx, rz) {
                if let Some(tc) = thermal_for_node(ctx.seed, &node).filter(|t| t.in_aabb(lo, hi)) {
                    apply_corridor(ctx, &tc, bl, mask, chunk);
                }
            }
        }
    }
}

/// 槽位 `5c` 组合子阶段：依次执行 A8（晶洞/盐丘）与 A9（地热烟囱热泉廊道）。
#[derive(Clone, Copy, Debug, Default)]
pub struct DeepChamberPass;

impl DeepChamberPass {
    /// 创建默认的 `5c` 子阶段。
    pub const fn new() -> Self {
        Self
    }
}

impl CavePass for DeepChamberPass {
    fn name(&self) -> &'static str {
        "cave-deep-5c"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        apply_a8(ctx, bl, mask, chunk);
        apply_a9(ctx, bl, mask, chunk);
    }
}
