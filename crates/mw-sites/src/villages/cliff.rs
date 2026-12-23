//! 峭壁悬廊石村（`village_cliff_gallery`）。
//!
//! 特点：**主动削切/夯筑挡土石崖**（不假设自然垂直断崖存在），
//! 多层木石悬廊栈道、之字形外挂楼梯、垂直梯井（`ladder_wood`/`hatch_wood`）、
//! 悬廊中段崖边钟楼（`bronze_bell`）与绞盘货台。

use super::buildings::{build_plot, rasterize_roads, HouseStyle};
use super::VillageOutput;
use crate::foundation::FoundationPolicy;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{PlotZone, SettlementPlan};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 构建峭壁悬廊石村的人工夯筑崖壁、多层悬廊、梯井、钟亭与嵌崖建筑。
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
    let cliff_stone = palette.villages.deep_stone;
    let cliff_z = az - 4;
    let wall_top = (ay + 15).min(242);

    // 1. 主动夯筑实心挡土石崖（横跨 19 格，厚 3 格，全部柱体实心落底，零悬空）。
    for x in (ax - 9)..=(ax + 9) {
        let local_top = wall_top - ((x - ax).abs() / 4);
        for z in (cliff_z - 2)..=cliff_z {
            out.fill_col_to_ground(seed, height, x, z, local_top, cliff_stone);
        }
    }

    // 2. 下层悬廊石台广场与崖边青铜钟楼（[ax, ay+2, az] 严格对齐 MarkerKind::BronzeBell）。
    for dz in -3..=2i64 {
        for dx in -4..=4i64 {
            let (x, z) = (ax + dx, az + dz);
            if dz == 2 || dx.abs() == 4 {
                out.fill_col_to_ground(seed, height, x, z, ay - 1, palette.cobble);
            }
            out.set(Pass::Foundation, [x, ay, z], palette.cobble, true);
            out.clear_col(x, ay + 1, ay + 4, z, palette.air);
        }
    }
    out.set(Pass::Shell, [ax, ay + 1, az], palette.fence, true);
    out.set(Pass::Fixtures, [ax, ay + 2, az], palette.bell, true);
    for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for y in (ay + 1)..=(ay + 3) {
            out.set(Pass::Shell, [ax + dx, y, az + dz], palette.huts.log, true);
        }
    }
    for dz in -1..=1i64 {
        for dx in -1..=1i64 {
            out.set(
                Pass::Shell,
                [ax + dx, ay + 4, az + dz],
                palette.planks,
                true,
            );
        }
    }

    // 3. 中层/高层木石悬廊栈道 + 垂直支撑托柱（所有托柱直接落底或锚入石崖）。
    for &gy in &[ay + 5, ay + 10] {
        for x in (ax - 8)..=(ax + 8) {
            for z in (cliff_z + 1)..=(cliff_z + 3) {
                out.set(Pass::Shell, [x, gy, z], palette.planks, true);
                out.clear_col(x, gy + 1, gy + 3, z, palette.air);
            }
            out.set(Pass::Shell, [x, gy + 1, cliff_z + 3], palette.fence, true);
            if (x - ax).rem_euclid(4) == 0 {
                out.fill_col_to_ground(seed, height, x, cliff_z + 3, gy - 1, palette.huts.log);
            }
        }
    }

    // 4. 之字形外挂楼梯（连接 ay -> ay+5 -> ay+10）与垂直梯井（ladder_wood + hatch_wood）。
    for step in 0..=4i64 {
        let sx = ax - 7 + step;
        let sy = ay + 1 + step;
        out.set(Pass::Shell, [sx, sy - 1, cliff_z + 2], palette.cobble, true);
        out.set(
            Pass::Shell,
            [sx, sy, cliff_z + 2],
            palette.villages.cobble_stairs,
            true,
        );
        out.clear_col(sx, sy + 1, sy + 3, cliff_z + 2, palette.air);
    }
    let (lx, lz) = (ax + 5, cliff_z + 1);
    for y in (ay + 1)..=(ay + 10) {
        out.set(Pass::Fixtures, [lx, y, lz], palette.huts.ladder, true);
    }
    out.set(Pass::Fixtures, [lx, ay + 5, lz], palette.huts.hatch, true);
    out.set(Pass::Fixtures, [lx, ay + 10, lz], palette.huts.hatch, true);

    // 5. 高层悬空绞盘货台 + 悬挂航标灯。
    for dx in 0..=2i64 {
        let hx = ax + 7 + dx;
        out.set(
            Pass::Shell,
            [hx, ay + 10, cliff_z + 2],
            palette.planks,
            true,
        );
        out.set(Pass::Shell, [hx, ay + 11, cliff_z + 2], palette.fence, true);
        if dx == 2 {
            out.set(
                Pass::Shell,
                [hx, ay + 12, cliff_z + 2],
                palette.huts.log,
                true,
            );
            out.set(
                Pass::Shell,
                [hx + 1, ay + 12, cliff_z + 2],
                palette.huts.log,
                true,
            );
            out.set(
                Pass::Fixtures,
                [hx + 1, ay + 11, cliff_z + 2],
                palette.huts.lantern_hanging,
                true,
            );
        }
    }

    // 6. 主干道路与嵌崖石村建筑。
    rasterize_roads(
        seed,
        &plan.roads,
        height,
        palette,
        palette.cobble,
        palette.villages.cobble_stairs,
        palette.planks,
        palette.cobble,
        out,
    );
    let style = HouseStyle {
        wall: palette.cobble,
        corner: cliff_stone,
        roof: palette.planks,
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
            Some(FoundationPolicy::HillsideDugout),
            style,
            height,
            palette,
            out,
        );
    }
}
