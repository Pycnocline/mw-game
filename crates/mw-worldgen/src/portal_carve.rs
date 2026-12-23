//! 六类地表-地下耦合入口（[`PortalSpec`]）的门控雕刻、口缘硬化与远景包络联动。
//!
//! 仅使用显式 `version = 2` 噪声/散列与纯整数运算，保持 `GENERATOR_VERSION = 1` 不变。
//! 空入口区块直接返回，零次 3D 采样；非解封列保留 `surface - 4` 洞顶保护。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::{column_envelope, ColumnEnvelope};
use crate::generator::GenCtx;
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};
use crate::portal_geom::{
    axes, classify, fissure_hit, hits_box, in_rim, reach, unlocks_column, Act, MIN_Y,
    PORTAL_VERSION, QUERY_PAD, SALT_FLOOR_DROP,
};
use crate::portals::{PortalKind, PortalSource, PortalSpec};
use crate::surface_ctx::{ExclusionMask, StageV2, SurfaceCtx};
use crate::terrain::SEA_LEVEL;

/// 3D 壁面粗糙度噪声盐值（间距 8，振幅 100）。
pub const SALT_PORTAL_WALL_ROUGH: u32 = 0xF20;
/// 喉道底高抖动散列盐值。
pub const SALT_PORTAL_FLOOR_DROP: u32 = SALT_FLOOR_DROP;

const ROOF_MARGIN: i64 = 4;

fn keep(ex: &dyn ExclusionMask, seed: i64, p: &PortalSpec, box4: (i64, i64, i64, i64)) -> bool {
    hits_box(seed, p, box4.0, box4.1, box4.2, box4.3)
        && !ex.excludes_surface(p.anchor.0, p.anchor.2, reach(seed, p))
}

fn query_unexcluded(
    src: &dyn PortalSource,
    ex: &dyn ExclusionMask,
    gen: &GenCtx,
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
) -> Vec<PortalSpec> {
    let mut out = src.portals_in(
        gen,
        x0 - QUERY_PAD,
        z0 - QUERY_PAD,
        x1 + QUERY_PAD,
        z1 + QUERY_PAD,
    );
    out.retain(|p| keep(ex, gen.seed, p, (x0, z0, x1, z1)));
    out
}

/// 包装 [`PortalSource`]，屏蔽与 [`ExclusionMask`] 相交的入口并按真实足迹放行跨区块查询。
pub struct MaskedPortals<'a> {
    inner: &'a dyn PortalSource,
    ex: &'a dyn ExclusionMask,
}

impl<'a> MaskedPortals<'a> {
    /// 构造带地表避让过滤的入口来源包装器。
    pub fn new(inner: &'a dyn PortalSource, ex: &'a dyn ExclusionMask) -> Self {
        Self { inner, ex }
    }
}

impl PortalSource for MaskedPortals<'_> {
    fn portals_in(&self, ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec> {
        query_unexcluded(self.inner, self.ex, ctx, x0, z0, x1, z1)
    }

    fn roof_unlock_y(&self, ctx: &GenCtx, x: i64, z: i64) -> Option<i64> {
        if self.ex.excludes_surface(x, z, 0) {
            return None;
        }
        self.portals_in(ctx, x, z, x, z)
            .into_iter()
            .filter(|s| unlocks_column(ctx.seed, s, x, z))
            .map(|s| s.throat_bottom)
            .min()
    }
}

/// 枚举与水平包围盒及其真实足迹/口缘环相交、且不被 [`ExclusionMask`] 覆盖的入口。
pub fn portals_in_unexcluded(
    ctx: &SurfaceCtx,
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
) -> Vec<PortalSpec> {
    query_unexcluded(ctx.portals, ctx.exclusions, ctx.gen, x0, z0, x1, z1)
}

/// 将未避让入口对单列远景包络的影响写入 `env`。
///
/// 仅 `Sinkhole(r >= 8)` 与满足条件的长 `ThermalFissure` 修正 `carve_hint`；
/// `CliffMouth`、`ResurgenceSpring` 与 `SinkingStream` 保持 `carve_hint` 不变；
/// `SeaCave` 在拱跨处写入 `bridge_span`。
pub fn apply_portal_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if ctx.exclusions.excludes_surface(x, z, 0) {
        return;
    }
    let hint = |cur: &mut Option<i64>, h: i64| *cur = Some(cur.map_or(h, |c| c.min(h)));
    for p in portals_in_unexcluded(ctx, x, z, x, z) {
        let (dx, dz, al, ac) = axes(&p, x, z);
        let r = i64::from(p.radius);
        let in_r = dx * dx + dz * dz <= r * r;
        match p.kind {
            PortalKind::Sinkhole if p.drops_far_height && p.radius >= 8 && in_r => {
                hint(&mut env.carve_hint, p.throat_bottom + 8);
            }
            PortalKind::ThermalFissure
                if p.drops_far_height
                    && p.radius >= 5
                    && fissure_hit(ctx.gen.seed, &p, al, ac, 1) =>
            {
                hint(&mut env.carve_hint, p.throat_bottom + 6);
            }
            PortalKind::SeaCave if in_r => {
                let ab = (SEA_LEVEL + r + 3).max(p.throat_bottom.clamp(MIN_Y, SEA_LEVEL - 2) + 5);
                if ab <= env.base_top.0 && env.bridge_span.is_none() {
                    env.bridge_span = Some((ab, env.base_top.0, ctx.gen.palette.stone));
                }
            }
            _ => {}
        }
    }
}

/// 计算叠加入口包络影响后的单列远景高度包络。
pub fn column_envelope_with_portals(ctx: &SurfaceCtx, x: i64, z: i64) -> ColumnEnvelope {
    let mut env = column_envelope(ctx.gen, x, z);
    apply_portal_envelope(ctx, x, z, &mut env);
    env
}

fn harden(pal: &Palette, id: BlockId) -> Option<BlockId> {
    match id {
        b if b == pal.sand => Some(pal.decor.sandstone),
        b if b == pal.red_sand => Some(pal.decor.limestone),
        b if b == pal.gravel => Some(pal.stone),
        _ => None,
    }
}

fn column_unlock(ctx: &SurfaceCtx, portals: &[PortalSpec], x: i64, z: i64) -> Option<i64> {
    let base = ctx.portals.roof_unlock_y(ctx.gen, x, z);
    let fissure = portals
        .iter()
        .filter(|p| p.kind == PortalKind::ThermalFissure && unlocks_column(ctx.gen.seed, p, x, z))
        .map(|p| p.throat_bottom)
        .min();
    match (base, fissure) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// 地表-地下六类耦合入口的门控雕刻阶段。
#[derive(Clone, Copy, Debug, Default)]
pub struct PortalCarveStage;

impl StageV2 for PortalCarveStage {
    fn name(&self) -> &'static str {
        "portal_carve"
    }

    fn apply_v2(&self, ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let ps = portals_in_unexcluded(ctx, ox, oz, ox + SIZE - 1, oz + SIZE - 1);
        if ps.is_empty() {
            return;
        }
        let (pal, seed) = (ctx.gen.palette, ctx.gen.seed);
        let rough = Layer::new_versioned(PORTAL_VERSION, SALT_PORTAL_WALL_ROUGH, 8, 100)
            .block3(seed, [ox, oy, oz]);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                if ctx.exclusions.excludes_surface(x, z, 0) {
                    continue;
                }
                let surf = ctx.gen.height.surface(seed, x, z);
                let (y0, y1) = (oy.max(MIN_Y), surf.min(oy + SIZE - 1));
                let unlock = column_unlock(ctx, &ps, x, z);
                let min_y = unlock.unwrap_or(MIN_Y).max(MIN_Y);
                let max_y = unlock.map_or((surf - ROOF_MARGIN).min(y1), |_| y1);
                let col = rough.column(x, z);
                let rim = ps.iter().any(|p| in_rim(seed, p, x, z));
                for y in y0..=y1 {
                    let Some(cur) = chunk.get(x, y, z).filter(|&b| b != pal.bedrock) else {
                        continue;
                    };
                    let pick = |p: &PortalSpec| {
                        let a = classify(seed, p, x, y, z, surf, col.at(y) / 100);
                        (a != Act::None && (a == Act::Seal || (y >= min_y && y <= max_y)))
                            .then_some(a)
                    };
                    let act = (y >= (min_y - 1).max(MIN_Y))
                        .then(|| ps.iter().find_map(pick))
                        .flatten()
                        .unwrap_or(Act::None);
                    let next = match act {
                        Act::Seal => Some(pal.stone),
                        Act::Vent if cur != pal.air => Some(pal.markers.gas_vent),
                        Act::Water => Some(pal.water),
                        Act::Air if cur != pal.air => Some(pal.air),
                        _ if rim => harden(pal, cur),
                        _ => None,
                    };
                    if let Some(id) = next {
                        chunk.set(x, y, z, id);
                    }
                }
            }
        }
    }
}
