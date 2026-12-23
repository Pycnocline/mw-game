//! `v2` 地下阶段序列的固定槽位装配、主干廊道雕刻、封顶门控与跨区块底面重力托底。
//!
//! 复用 [`CavePipelineV2`]、[`CavePass`]、[`CaveBlocksV2`] 与 [`CaveMask`]，
//! 封顶突破仅在 [`PortalSource::roof_unlock_y`] 放行范围内允许。

use std::sync::Arc;

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{
    edges_for_aabb, is_minor_tunnel, minor_tunnel_open, point_in_corridor, MINOR_A_LAYER,
    MINOR_B_LAYER, WARP_LAYER,
};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_zones::{zone_at, ZoneParams};
use crate::generator::{GenCtx, Stage};
use crate::palette::BlockId;
use crate::portals::{NoPortals, PortalSource};
use crate::v2_dispatch::{CaveBlocksV2, CavePass, CavePipelineV2};

const MIN_CARVE_Y: i64 = 2;
const ROOF_MARGIN: i64 = 4;

/// 地下 `v2` 阶段序列固定子阶段槽位，预留 `4b`–`6a`。
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CavePassSlot {
    /// `4a`：主干连通图廊道与限流次级毛细隧道。
    Graph4a = 0,
    /// `4b`：预留洞厅原型槽位。
    Hall4b = 1,
    /// `4c`：预留洞厅原型槽位。
    Hall4c = 2,
    /// `5a`：预留深层原型槽位。
    Deep5a = 3,
    /// `5b`：预留深层原型槽位。
    Deep5b = 4,
    /// `5c`：预留深层原型槽位。
    Deep5c = 5,
    /// `6a`：预留地下装饰与次生体槽位。
    Decor6a = 6,
}

impl CavePassSlot {
    /// 固定槽位总数。
    pub const COUNT: usize = 7;
}

/// 按固定槽位顺序装配既有 [`CavePipelineV2`] 的构建器。
pub struct CavePipelineSlots {
    blocks: CaveBlocksV2,
    slots: [Option<Box<dyn CavePass>>; CavePassSlot::COUNT],
}

impl CavePipelineSlots {
    /// 创建全部槽位为空的装配器。
    pub fn new(blocks: CaveBlocksV2) -> Self {
        Self {
            blocks,
            slots: std::array::from_fn(|_| None),
        }
    }

    /// 创建已接线 `4a` 主干廊道阶段的默认装配器。
    pub fn standard(blocks: CaveBlocksV2, portals: Arc<dyn PortalSource>) -> Self {
        let p = Box::new(GraphCorridorPass::with_portals(portals));
        Self::new(blocks).with_slot(CavePassSlot::Graph4a, p)
    }

    /// 注册子阶段至指定固定槽位（重复注册覆盖旧值）。
    pub fn with_slot(mut self, slot: CavePassSlot, pass: Box<dyn CavePass>) -> Self {
        self.slots[slot as usize] = Some(pass);
        self
    }

    /// 查询指定槽位是否已注册子阶段。
    pub fn occupied(&self, slot: CavePassSlot) -> bool {
        self.slots[slot as usize].is_some()
    }

    /// 按 `4a → 4b → 4c → 5a → 5b → 5c → 6a` 顺序构建 [`CavePipelineV2`]。
    pub fn build(self) -> CavePipelineV2 {
        self.slots
            .into_iter()
            .flatten()
            .fold(CavePipelineV2::new(self.blocks), |p, s| p.with_pass(s))
    }
}

/// 判定 `(x, y, z)` 是否允许雕刻（非入口列保留 `surface - 4` 封顶）。
pub fn can_carve_at(
    ctx: &GenCtx,
    portals: &dyn PortalSource,
    x: i64,
    y: i64,
    z: i64,
    surf: i64,
) -> bool {
    y >= MIN_CARVE_Y
        && (y <= surf - ROOF_MARGIN || portals.roof_unlock_y(ctx, x, z).is_some_and(|u| y >= u))
}

/// 按纯高度与连通图/次级隧道规则判定 `(x, y, z)` 是否理论开挖。
pub fn eval_open(
    ctx: &GenCtx,
    portals: &dyn PortalSource,
    zone: ZoneParams,
    x: i64,
    y: i64,
    z: i64,
) -> bool {
    let surf = ctx.height.surface(ctx.seed, x, z);
    if !can_carve_at(ctx, portals, x, y, z, surf) {
        return false;
    }
    let w = WARP_LAYER.sample3(ctx.seed, x, y, z);
    let edges = edges_for_aabb(ctx.seed, x, y, z, x, y, z);
    edges
        .iter()
        .any(|(r, pts)| point_in_corridor(&r.edge, pts, x, y, z, w))
        || is_minor_tunnel(ctx.seed, zone_at(surf, y, zone), x, y, z)
}

fn support_of(ctx: &GenCtx, id: BlockId) -> Option<BlockId> {
    let p = ctx.palette;
    if id == p.sand || id == p.red_sand {
        Some(p.decor.sandstone)
    } else if id == p.gravel {
        Some(p.stone)
    } else {
        None
    }
}

/// 补查区块底面 `y == oy`：下方 `oy - 1` 理论开挖时原地硬化重力方块。
pub fn harden_chunk_bottom(
    ctx: &GenCtx,
    portals: &dyn PortalSource,
    zone: ZoneParams,
    chunk: &mut dyn ChunkAccess,
) -> usize {
    let (ox, oy, oz) = chunk.origin();
    if oy <= MIN_CARVE_Y {
        return 0;
    }
    let mut n = 0;
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let Some(sup) = chunk.get(x, oy, z).and_then(|id| support_of(ctx, id)) else {
                continue;
            };
            if eval_open(ctx, portals, zone, x, oy - 1, z) {
                chunk.set(x, oy, z, sup);
                n += 1;
            }
        }
    }
    n
}

/// `4a` 主干廊道雕刻与限流次级毛细隧道子阶段。
pub struct GraphCorridorPass {
    portals: Arc<dyn PortalSource>,
}

impl Default for GraphCorridorPass {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphCorridorPass {
    /// 使用空入口来源创建 `4a` 子阶段（严格保留 `surface - 4` 封顶）。
    pub fn new() -> Self {
        Self {
            portals: Arc::new(NoPortals),
        }
    }

    /// 使用指定入口来源创建 `4a` 子阶段（放行 [`PortalSource::roof_unlock_y`] 列）。
    pub fn with_portals(portals: Arc<dyn PortalSource>) -> Self {
        Self { portals }
    }
}

impl CavePass for GraphCorridorPass {
    fn name(&self) -> &'static str {
        "cave-graph-4a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        zone: ZoneParams,
        _: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = chunk.origin();
        let s = ctx.seed;
        let edges = edges_for_aabb(s, ox, oy, oz, ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1);
        let warp = (!edges.is_empty()).then(|| WARP_LAYER.block3(s, [ox, oy, oz]));
        let (ma_b, mb_b) = (
            MINOR_A_LAYER.block3(s, [ox, oy, oz]),
            MINOR_B_LAYER.block3(s, [ox, oy, oz]),
        );
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                let surf = ctx.height.surface(s, x, z);
                let unlock = self.portals.roof_unlock_y(ctx, x, z);
                let (y0, y1) = (
                    oy.max(MIN_CARVE_Y),
                    unlock
                        .map_or(surf - ROOF_MARGIN, |_| surf)
                        .min(oy + SIZE - 1),
                );
                if y0 > y1 {
                    continue;
                }
                let (wc, ma, mb) = (
                    warp.as_ref().map(|w| w.column(x, z)),
                    ma_b.column(x, z),
                    mb_b.column(x, z),
                );
                for y in y0..=y1 {
                    let ly = (y - oy) as usize;
                    if (y > surf - ROOF_MARGIN && unlock.is_none_or(|u| y < u))
                        || mask.is_protected(lx, ly, lz)
                    {
                        continue;
                    }
                    let w = wc.as_ref().map_or(0, |c| c.at(y));
                    let kind = if edges
                        .iter()
                        .any(|(r, pts)| point_in_corridor(&r.edge, pts, x, y, z, w))
                    {
                        Some(CaveKind::SpineEdge)
                    } else if minor_tunnel_open(y, zone_at(surf, y, zone), ma.at(y), mb.at(y)) {
                        Some(CaveKind::MinorTunnel)
                    } else {
                        None
                    };
                    if let Some(k) = kind {
                        let prev = mask.kind(lx, ly, lz);
                        mask.set_kind_if_higher(lx, ly, lz, k);
                        if prev != mask.kind(lx, ly, lz)
                            && chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b))
                        {
                            chunk.set(x, y, z, ctx.palette.air);
                        }
                    }
                }
            }
        }
        let _ = harden_chunk_bottom(ctx, self.portals.as_ref(), zone, chunk);
    }
}

/// 包装既有 [`CavePipelineV2`] 并在执行后补查 `y == oy` 跨区块底面托底。
pub struct CaveStageV2 {
    /// 复用的地下 `v2` 阶段序列实例。
    pub pipeline: CavePipelineV2,
    portals: Arc<dyn PortalSource>,
}

impl CaveStageV2 {
    /// 以默认 `4a` 槽位构建 [`CaveStageV2`]。
    pub fn standard(blocks: CaveBlocksV2, portals: Arc<dyn PortalSource>) -> Self {
        Self {
            pipeline: CavePipelineSlots::standard(blocks, Arc::clone(&portals)).build(),
            portals,
        }
    }

    /// 包装自定义槽位装配得到的 [`CavePipelineV2`]。
    pub fn new(pipeline: CavePipelineV2, portals: Arc<dyn PortalSource>) -> Self {
        Self { pipeline, portals }
    }

    /// 执行全部子阶段与底面重力托底，返回最终栈内 [`CaveMask`]。
    pub fn run_with_mask(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) -> CaveMask {
        let (ox, _, oz) = chunk.origin();
        let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
        let mask = self.pipeline.run_passes(ctx, chunk);
        let _ = harden_chunk_bottom(ctx, self.portals.as_ref(), zone, chunk);
        mask
    }
}

impl Stage for CaveStageV2 {
    fn name(&self) -> &'static str {
        "cave-v2"
    }
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let _ = self.run_with_mask(ctx, chunk);
    }
}
