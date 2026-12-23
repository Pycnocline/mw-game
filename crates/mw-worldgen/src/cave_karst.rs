//! 喀斯特溶蚀系洞穴原型（槽位 `4b`）：A1 天坑竖井与落水洞、A2 钙华阶梯溶洞与挂壁水池。
//!
//! 全部散列与噪声显式绑定 `version = 2`（salt `0xE30..=0xE3B`）并使用纯整数运算，
//! 复用 [`CaveMask`]、[`CaveBlocksV2`]、[`CavePass`] 与 [`PortalSource`]。

use std::sync::Arc;

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, REGION};
pub use crate::cave_karst_geom::{
    a1_spec_from_node, a1_spec_from_portal, a2_spec_from_node, atan2_int, A1Spec, A2Spec,
    SALT_A1_CONE, SALT_A1_LEDGE, SALT_A1_POOL, SALT_A1_WARP, SALT_A2_AXIS, SALT_A2_DRIP,
    SALT_A2_RIM_WARP, SALT_A2_STEP_H,
};
use crate::cave_karst_geom::{KARST_VERSION, MIN_Y, ROOF_MARGIN};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::portals::{NoPortals, PortalKind, PortalSource};
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

fn harden_mouth_cell(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, x: i64, y: i64, z: i64) {
    let p = ctx.palette;
    if let Some(id) = chunk.get(x, y, z) {
        if id == p.sand || id == p.red_sand {
            chunk.set(x, y, z, p.decor.sandstone);
        } else if id == p.gravel {
            chunk.set(x, y, z, p.stone);
        }
    }
}

fn apply_a1(
    ctx: &GenCtx,
    portals: &dyn PortalSource,
    a: &A1Spec,
    m: &mut CaveMask,
    c: &mut dyn ChunkAccess,
) {
    let (o, p) = (c.origin(), ctx.palette);
    let (x0, x1) = (o.0.max(a.cx - 20), (o.0 + SIZE - 1).min(a.cx + 20));
    let (z0, z1) = (o.2.max(a.cz - 20), (o.2 + SIZE - 1).min(a.cz + 20));
    let (y0, y1) = (o.1.max(a.y_bot - 1), (o.1 + SIZE - 1).min(a.y_top));
    let mut put = |c: &mut dyn ChunkAccess, x, y, z, f, blk| {
        let (lx, ly, lz) = ((x - o.0) as usize, (y - o.1) as usize, (z - o.2) as usize);
        if !m.is_protected(lx, ly, lz) && c.get(x, y, z) != Some(p.bedrock) {
            m.set_kind_if_higher(lx, ly, lz, CaveKind::A1Sinkhole);
            m.add_flags(lx, ly, lz, f);
            c.set(x, y, z, blk);
        }
    };
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (dx, dz) = (x - a.cx, z - a.cz);
            let d = ((dx * dx + dz * dz) as u64).isqrt() as i64;
            if d > 20 {
                continue;
            }
            let surf = ctx.height.surface(ctx.seed, x, z);
            let unlock = a
                .portal_aligned
                .then(|| portals.roof_unlock_y(ctx, x, z))
                .flatten();
            let h_cone = a.y_bot + (a.r_cone - d).max(0) * 2 / 3;
            for y in y0..=y1 {
                if y < MIN_Y || (y > surf - ROOF_MARGIN && unlock.is_none_or(|u| y < u)) {
                    continue;
                }
                let r = a.radius_at(ctx.seed, x, y, z);
                if d > r {
                    if y >= a.y_top - 3 && d <= r + 3 {
                        harden_mouth_cell(ctx, c, x, y, z);
                    }
                    continue;
                }
                if y == a.y_bot - 1 {
                    put(c, x, y, z, CaveMask::FLAG_LINED, p.stone);
                } else if a.is_spiral_ledge(dx, y, dz, d, r) {
                    put(c, x, y, z, CaveMask::FLAG_PROTECT, p.stone);
                } else if !a.has_spiral && a.depth() > 12 && y < a.y_bot + a.pool_depth {
                    put(c, x, y, z, CaveMask::FLAG_FLOODED, p.water);
                } else if a.has_spiral && y <= h_cone {
                    let b = if y == h_cone && d < r - 3 && y < a.y_top - 3 {
                        p.gravel
                    } else {
                        p.decor.limestone
                    };
                    put(c, x, y, z, 0, b);
                } else if d < r {
                    put(c, x, y, z, 0, p.air);
                }
            }
        }
    }
}

fn apply_a2(
    ctx: &GenCtx,
    blocks: &CaveBlocksV2,
    a: &A2Spec,
    m: &mut CaveMask,
    c: &mut dyn ChunkAccess,
) {
    let (o, p, trav) = (c.origin(), ctx.palette, blocks.travertine_or(ctx.palette));
    let pad = a.length + a.half_width + 4;
    if o.0 + SIZE - 1 < a.x0 - pad
        || o.0 > a.x0 + pad
        || o.2 + SIZE - 1 < a.z0 - pad
        || o.2 > a.z0 + pad
    {
        return;
    }
    let mut put = |x, y, z, f, blk| {
        let (lx, ly, lz) = ((x - o.0) as usize, (y - o.1) as usize, (z - o.2) as usize);
        if !m.is_protected(lx, ly, lz) && c.get(x, y, z) != Some(p.bedrock) {
            m.set_kind_if_higher(lx, ly, lz, CaveKind::A2Travertine);
            m.add_flags(lx, ly, lz, f);
            c.set(x, y, z, blk);
        }
    };
    for z in o.2..o.2 + SIZE {
        for x in o.0..o.0 + SIZE {
            let (s, perp) = a.project(x, z);
            if !(0..=a.length).contains(&s) || perp.abs() > a.half_width {
                continue;
            }
            let (surf, ys) = (ctx.height.surface(ctx.seed, x, z), a.step_y(ctx.seed, x, z));
            let yc = a.ceil_y(ys, perp).min(surf - ROOF_MARGIN);
            let rim = a.is_rim(ctx.seed, x, z);
            let drip = yc - 2 > ys + 3
                && below(
                    hash2_versioned(KARST_VERSION, ctx.seed, SALT_A2_DRIP, x, z),
                    24,
                ) == 0;
            for y in o.1.max((ys - 1).max(MIN_Y))..=(o.1 + SIZE - 1).min(yc) {
                if y <= ys || (y == ys + 1 && rim) {
                    put(x, y, z, CaveMask::FLAG_LINED, trav);
                } else if y == ys + 1 {
                    if y < surf - ROOF_MARGIN {
                        put(x, y, z, CaveMask::FLAG_FLOODED, p.water);
                    }
                } else if drip && y >= yc - 1 {
                    put(x, y, z, 0, trav);
                } else {
                    put(x, y, z, 0, p.air);
                }
            }
        }
    }
}

/// 槽位 `4b`：喀斯特溶蚀系（A1 天坑竖井 + A2 钙华阶梯溶洞）子阶段。
pub struct KarstPass {
    portals: Arc<dyn PortalSource>,
}

impl Default for KarstPass {
    fn default() -> Self {
        Self::new()
    }
}

impl KarstPass {
    /// 使用空入口来源创建 `4b` 子阶段（严格封顶 `surface - 4`）。
    pub fn new() -> Self {
        Self {
            portals: Arc::new(NoPortals),
        }
    }

    /// 使用指定入口来源创建 `4b` 子阶段（对齐 [`PortalKind::Sinkhole`] 突破封顶）。
    pub fn with_portals(portals: Arc<dyn PortalSource>) -> Self {
        Self { portals }
    }
}

impl CavePass for KarstPass {
    fn name(&self) -> &'static str {
        "cave-karst-4b"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _zone: ZoneParams,
        blocks: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, _, oz) = chunk.origin();
        let (rx0, rx1) = (
            (ox - 88).div_euclid(REGION),
            (ox + SIZE + 87).div_euclid(REGION),
        );
        let (rz0, rz1) = (
            (oz - 88).div_euclid(REGION),
            (oz + SIZE + 87).div_euclid(REGION),
        );
        for rz in rz0..=rz1 {
            for rx in rx0..=rx1 {
                for n in region_nodes(ctx.seed, rx, rz) {
                    let s = ctx.height.surface(ctx.seed, n.x, n.z);
                    match n.kind {
                        CaveKind::A1Sinkhole => {
                            let a1 = a1_spec_from_node(ctx.seed, &n, s);
                            apply_a1(ctx, self.portals.as_ref(), &a1, mask, chunk);
                        }
                        CaveKind::A2Travertine => {
                            let a2 = a2_spec_from_node(ctx.seed, &n, s);
                            apply_a2(ctx, blocks, &a2, mask, chunk);
                        }
                        _ => {}
                    }
                }
            }
        }
        for p in self
            .portals
            .portals_in(ctx, ox - 20, oz - 20, ox + SIZE + 19, oz + SIZE + 19)
            .into_iter()
            .filter(|p| p.kind == PortalKind::Sinkhole)
        {
            let a1 = a1_spec_from_portal(ctx.seed, &p);
            apply_a1(ctx, self.portals.as_ref(), &a1, mask, chunk);
        }
    }
}
