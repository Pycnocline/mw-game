//! 梯田山地村落（`village_terraced_hamlet`）。
//!
//! 特点：`RetainingTerrace` 挡土石墙、等高线折返石阶路、挡土墙外梯田农圃、
//! 山腰半圆石台青铜钟亭与水源石槽。

use super::buildings::{build_plot, rasterize_roads, HouseStyle};
use super::VillageOutput;
use crate::foundation::FoundationPolicy;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{PlotZone, SettlementPlan};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 构建梯田山地村落全部地形挡土墙、钟亭广场、梯田农圃与差异化建筑。
pub(crate) fn build(
    seed: i64,
    site: &PlannedSite,
    plan: &SettlementPlan,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let biome = site.metrics.dominant_biome;
    let theme = palette.theme(biome);
    let [ax, ay, az] = site.anchor;

    // 1. 山腰半圆石台广场（挡土墙落底）+ 青铜钟亭。
    for dz in -4..=4i64 {
        for dx in -4..=4i64 {
            if dx * dx + dz * dz > 19 {
                continue;
            }
            let (x, z) = (ax + dx, az + dz);
            out.fill_col_to_ground(seed, height, x, z, ay - 1, palette.cobble);
            out.set(Pass::Foundation, [x, ay, z], palette.cobble, true);
            out.clear_col(x, ay + 1, ay + 6, z, palette.air);
        }
    }
    // 广场边缘水源石槽。
    for dx in -2..=-1i64 {
        out.set(Pass::Shell, [ax + dx, ay + 1, az + 3], palette.cobble, true);
    }
    out.set(Pass::Shell, [ax, ay, az + 3], palette.huts.water, true);
    out.set(Pass::Shell, [ax + 1, ay, az + 3], palette.huts.water, true);
    out.set(Pass::Shell, [ax + 2, ay + 1, az + 3], palette.cobble, true);
    out.set(Pass::Shell, [ax, ay + 1, az + 4], palette.cobble, true);
    out.set(Pass::Shell, [ax + 1, ay + 1, az + 4], palette.cobble, true);

    // 青铜钟亭（[ax, ay+2, az] 严格对齐 MarkerKind::BronzeBell）。
    out.set(Pass::Shell, [ax, ay + 1, az], palette.fence, true);
    out.set(Pass::Fixtures, [ax, ay + 2, az], palette.bell, true);
    for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for y in (ay + 1)..=(ay + 3) {
            out.set(Pass::Shell, [ax + dx, y, az + dz], palette.fence, true);
        }
    }
    for dz in -2..=2i64 {
        for dx in -2..=2i64 {
            let rim = dx.abs() == 2 || dz.abs() == 2;
            out.set(
                Pass::Shell,
                [ax + dx, ay + 4, az + dz],
                if rim {
                    palette.huts.cobble_slab
                } else {
                    palette.planks
                },
                true,
            );
        }
    }
    out.set(
        Pass::Shell,
        [ax, ay + 5, az],
        palette.huts.cobble_slab,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 1, ay + 3, az],
        palette.huts.lantern_hanging,
        true,
    );

    // 2. 折返石阶路与挡土墙外小型梯田农圃。
    rasterize_roads(
        seed,
        &plan.roads,
        height,
        palette,
        palette.huts.cobble_slab,
        palette.villages.stone_stairs,
        palette.planks,
        palette.cobble,
        out,
    );
    let ty = (ay - 2).max(16);
    for dz in -3..=3i64 {
        let tx = ax + 7;
        let tz = az + dz;
        out.fill_col_to_ground(seed, height, tx, tz, ty - 1, palette.cobble);
        out.fill_col_to_ground(seed, height, tx + 1, tz, ty - 1, palette.cobble);
        out.set(Pass::Foundation, [tx, ty, tz], palette.villages.dirt, true);
        out.set(
            Pass::Foundation,
            [tx + 1, ty, tz],
            palette.villages.dirt,
            true,
        );
        if dz == 0 {
            out.set(Pass::Shell, [tx, ty, tz], palette.huts.water, true);
        }
        out.clear_col(tx, ty + 1, ty + 2, tz, palette.air);
        out.clear_col(tx + 1, ty + 1, ty + 2, tz, palette.air);
        if dz.abs() == 3 {
            out.set(Pass::Shell, [tx, ty + 1, tz], palette.fence, true);
            out.set(Pass::Shell, [tx + 1, ty + 1, tz], palette.fence, true);
        } else if dz.rem_euclid(2) == 0 {
            out.set(
                Pass::Fixtures,
                [tx + 1, ty + 1, tz],
                palette.villages.bloom_gold,
                false,
            );
        }
    }

    // 3. 梯田住宅与工坊（统一 RetainingTerrace 挡土裙边）。
    let style = HouseStyle {
        wall: theme.wall_primary,
        corner: palette.cobble,
        roof: theme.roof,
        trim: palette.huts.cobble_slab,
        floor: palette.planks,
        dome: false,
        cloth_awning: false,
        wall_h: 3,
    };
    for (idx, plot) in plan.plots.iter().enumerate() {
        if plot.zone == PlotZone::Anchor {
            continue;
        }
        build_plot(
            seed,
            plot,
            idx,
            biome,
            Some(FoundationPolicy::RetainingTerrace),
            style,
            height,
            palette,
            out,
        );
    }
}
