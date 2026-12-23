//! 冻原半地穴聚炉营（`village_tundra_hearthcamp`）。
//!
//! 特点：下沉石围聚炉广场（常燃 `campfire` + `stool` + `bronze_bell` 防雪钟）、
//! 放射避风短道、厚 `permafrost`/`cobble` 保温半地穴拱屋与柴棚。

use super::buildings::{build_plot, rasterize_roads, HouseStyle};
use super::VillageOutput;
use crate::foundation::FoundationPolicy;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{PlotZone, SettlementPlan};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 构建冻原半地穴聚炉营的聚炉广场、避风雪墙、柴棚与保温穹顶拱屋。
pub(crate) fn build(
    seed: i64,
    site: &PlannedSite,
    plan: &SettlementPlan,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let biome = site.metrics.dominant_biome;
    let [ax, ay, az] = site.anchor;
    let pf = palette.huts.permafrost;

    // 1. 下沉石围聚炉广场（[ax, ay+1, az] 严格对齐 MarkerKind::HearthCampfire）。
    for dz in -4..=4i64 {
        for dx in -4..=4i64 {
            let d2 = dx * dx + dz * dz;
            if d2 > 18 {
                continue;
            }
            let (x, z) = (ax + dx, az + dz);
            out.fill_col_to_ground(seed, height, x, z, ay - 1, pf);
            out.set(Pass::Foundation, [x, ay, z], palette.cobble, true);
            out.clear_col(x, ay + 1, ay + 4, z, palette.air);
            if d2 >= 13 && (dx.abs() != 1 && dz.abs() != 1) {
                out.set(Pass::Shell, [x, ay + 1, z], palette.huts.snow, true);
            }
        }
    }
    out.fire([ax, ay + 1, az], palette.campfire);
    for (sx, sz) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
        out.set(
            Pass::Fixtures,
            [ax + sx, ay + 1, az + sz],
            palette.huts.stool,
            true,
        );
    }
    // 防雪青铜钟架。
    for y in (ay + 1)..=(ay + 3) {
        out.set(Pass::Shell, [ax + 2, y, az - 2], palette.huts.log, true);
    }
    out.set(
        Pass::Shell,
        [ax + 1, ay + 3, az - 2],
        palette.huts.log,
        true,
    );
    out.set(Pass::Fixtures, [ax + 1, ay + 2, az - 2], palette.bell, true);
    out.set(
        Pass::Fixtures,
        [ax - 2, ay + 2, az + 2],
        palette.lantern,
        true,
    );

    // 2. 放射避风短道与两侧圆木/雪墙挡风篱。
    for rt in &plan.roads {
        let [x, y, z] = rt.pos;
        if (x - ax).abs() <= 14 && (z - az).abs() <= 14 && (x + z).rem_euclid(5) == 0 {
            out.set(Pass::Shell, [x, y + 1, z], palette.fence, false);
        }
    }
    rasterize_roads(
        seed,
        &plan.roads,
        height,
        palette,
        palette.cobble,
        palette.huts.cobble_slab,
        palette.planks,
        pf,
        out,
    );

    // 3. 避风柴棚与炭储备箱。
    let (fx, fz) = (ax - 5, az + 3);
    for oz in 0..=2i64 {
        for ox in 0..=2i64 {
            out.fill_col_to_ground(seed, height, fx + ox, fz + oz, ay - 1, pf);
            out.set(
                Pass::Foundation,
                [fx + ox, ay, fz + oz],
                palette.planks,
                true,
            );
            out.set(
                Pass::Shell,
                [fx + ox, ay + 3, fz + oz],
                palette.huts.plank_slab,
                true,
            );
        }
    }
    out.set(
        Pass::Fixtures,
        [fx + 1, ay + 1, fz + 1],
        palette.huts.log,
        true,
    );
    out.set(
        Pass::Fixtures,
        [fx + 1, ay + 1, fz],
        palette.huts.coal_block,
        true,
    );
    out.set(
        Pass::Fixtures,
        [fx + 2, ay + 1, fz + 1],
        palette.chest,
        true,
    );

    // 4. 半地穴厚永冻土/圆石穹顶住宅与工坊。
    let style = HouseStyle {
        wall: pf,
        corner: palette.cobble,
        roof: palette.huts.snow,
        trim: palette.cobble,
        floor: palette.planks,
        dome: true,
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
            Some(FoundationPolicy::HillsideDugout),
            style,
            height,
            palette,
            out,
        );
    }
}
