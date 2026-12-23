//! 聚落场地-图规划结果到 [`ChunkOp`] 的确定性栅格化。
//!
//! 中心公共锚点写入与 [`crate::settlement::plan_settlement`] 输出的 `anchor_markers` 严格对齐；
//! 每个地块独立选择四档 [`FoundationPolicy`]，纯底座农田使用泥土/水沟/木栅栏/野花表达。

use crate::compile::ChunkOp;
use crate::foundation::{build_foundation_ops, footprint_relief, FoundationPolicy};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{
    plan_settlement, Plot, PlotZone, SettlementAnchorKind, SettlementRoadKind,
};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 将 `Tier::Village` 聚落规划栅格化为按 `(pass, y, z, x)` 排序的写入操作。
pub fn build_settlement_ops(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    let plan = plan_settlement(seed, site, height);
    let biome = site.metrics.dominant_biome;
    let theme = palette.theme(biome);
    let mut ops = Vec::new();
    // 1. 中心广场地基与公共锚点。
    let [ax, ay, az] = site.anchor;
    let pz = plan.plaza;
    let (_, _, p_dh, p_wp) = footprint_relief(seed, height, pz.min_x, pz.min_z, pz.max_x, pz.max_z);
    let p_policy = FoundationPolicy::select(p_dh, p_wp, biome, false);
    ops.extend(build_foundation_ops(
        seed,
        p_policy,
        biome,
        [pz.min_x, pz.min_z, pz.max_x, pz.max_z],
        ay,
        height,
        palette,
        &[],
    ));
    let mut put = |pass: Pass, world: [i64; 3], block| {
        if (1..255).contains(&world[1]) {
            ops.push(ChunkOp { pass, world, block });
        }
    };
    for z in pz.min_z..=pz.max_z {
        for x in pz.min_x..=pz.max_x {
            put(Pass::Foundation, [x, ay, z], theme.floor);
            put(Pass::Excavate, [x, ay + 1, z], palette.air);
            put(Pass::Excavate, [x, ay + 2, z], palette.air);
        }
    }
    match plan.anchor_kind {
        SettlementAnchorKind::WellSquare => {
            put(Pass::Shell, [ax, ay, az], palette.huts.water);
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                put(Pass::Shell, [ax + dx, ay + 1, az + dz], palette.cobble);
            }
            put(Pass::Shell, [ax + 2, ay + 1, az], palette.fence);
            put(Pass::Fixtures, [ax + 2, ay + 2, az], palette.bell);
        }
        SettlementAnchorKind::BellPavilion => {
            put(Pass::Shell, [ax, ay + 1, az], palette.fence);
            put(Pass::Fixtures, [ax, ay + 2, az], palette.bell);
            for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                put(Pass::Shell, [ax + dx, ay + 1, az + dz], palette.fence);
                put(Pass::Shell, [ax + dx, ay + 2, az + dz], palette.fence);
            }
        }
        SettlementAnchorKind::OasisPool => {
            put(Pass::Shell, [ax, ay, az], palette.huts.water);
            put(Pass::Shell, [ax + 1, ay, az], palette.huts.water);
            put(Pass::Shell, [ax - 1, ay, az], palette.huts.water);
        }
        SettlementAnchorKind::Dock => {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    put(Pass::Shell, [ax + dx, ay + 1, az + dz], palette.planks);
                }
            }
        }
        SettlementAnchorKind::TundraHearth => {
            put(Pass::Shell, [ax, ay, az], palette.cobble);
            put(Pass::Fixtures, [ax, ay + 1, az], palette.campfire);
        }
    }

    // 2. 顺坡主干道路格（台阶/栈道/碎石步道）。
    for rt in &plan.roads {
        let block = match rt.kind {
            SettlementRoadKind::Boardwalk => palette.planks,
            SettlementRoadKind::Stepped => palette.cobble,
            SettlementRoadKind::Path => palette.huts.cobble_slab,
        };
        put(Pass::Foundation, rt.pos, block);
    }

    // 3. 各剖分地块：独立地基策略 + 底座功能标识物。
    for plot in &plan.plots {
        if plot.zone == PlotZone::Anchor {
            continue;
        }
        rasterize_plot(seed, plot, biome, height, palette, &mut ops);
    }

    ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    ops
}

fn rasterize_plot(
    seed: i64,
    plot: &Plot,
    biome: mw_worldgen::biome::Biome,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    ops: &mut Vec<ChunkOp>,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    let (_, _, dh, wp) = footprint_relief(seed, height, r.min_x, r.min_z, r.max_x, r.max_z);
    let policy = FoundationPolicy::select(dh, wp, biome, false);
    let theme = palette.theme(biome);
    ops.extend(build_foundation_ops(
        seed,
        policy,
        biome,
        [r.min_x, r.min_z, r.max_x, r.max_z],
        fy,
        height,
        palette,
        &[],
    ));
    let mut put = |pass: Pass, world: [i64; 3], block| {
        if (1..255).contains(&world[1]) {
            ops.push(ChunkOp { pass, world, block });
        }
    };
    let floor = match plot.zone {
        PlotZone::Farmer => palette.env.moss_stone,
        PlotZone::CargoYard => palette.cobble,
        _ => theme.floor,
    };
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let edge = x == r.min_x || x == r.max_x || z == r.min_z || z == r.max_z;
            put(Pass::Foundation, [x, fy, z], floor);
            put(Pass::Excavate, [x, fy + 1, z], palette.air);
            put(Pass::Excavate, [x, fy + 2, z], palette.air);
            if edge && plot.zone == PlotZone::Farmer && !(x == r.min_x + 1 && z == r.min_z) {
                put(Pass::Shell, [x, fy + 1, z], palette.fence);
            }
        }
    }
    if plot.zone == PlotZone::Farmer {
        // 农田院落：水沟 + 围栏（预留 Tag::FarmPlot 供外部农作包升级为活态耕地）。
        let wx = r.min_x + 2;
        let wz = r.min_z + 2;
        put(Pass::Shell, [wx, fy, wz], palette.huts.water);
    }
    if let Some(bed) = plot.bed_pos {
        put(Pass::Fixtures, bed, palette.huts.bed);
        put(
            Pass::Fixtures,
            [r.min_x + 1, fy + 1, r.max_z - 1],
            palette.lantern,
        );
    }
    if let Some(ws) = plot.workstation_pos {
        let block = match plot.zone {
            PlotZone::Smith => palette.furnace,
            _ => palette.workbench,
        };
        put(Pass::Fixtures, ws, block);
    }
}
