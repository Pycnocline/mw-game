//! 河湾栈桥集镇（`village_river_boardwalk`）。
//!
//! 特点：`StiltsAndPiers` 落底桩基、弧形木板栈道、跨河木拱桥、
//! 双船坞小码头、桥头双层渡口亭（配 `bronze_bell` 与 `lantern_hanging` 航标）。

use super::buildings::{build_plot, rasterize_roads, HouseStyle};
use super::VillageOutput;
use crate::foundation::FoundationPolicy;
use crate::grammar::arch_curve_y;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{PlotZone, SettlementPlan};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 构建河湾栈桥集镇的弧形栈道、木拱桥、双码头、渡口亭与临水建筑。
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
    let deck_y = ay + 1;
    let pier_mat = palette.huts.log;

    // 1. 中心渡口码头甲板（[ax, ay+1, az] 严格对齐 MarkerKind::DockPlank）与落底桩柱。
    for dz in -3..=3i64 {
        for dx in -3..=3i64 {
            let (x, z) = (ax + dx, az + dz);
            if dx.abs() == 3 || dz.abs() == 3 || (dx == 0 && dz == 0) {
                out.fill_col_to_ground(seed, height, x, z, ay, pier_mat);
            }
            out.set(Pass::Shell, [x, deck_y, z], palette.planks, true);
            out.clear_col(x, deck_y + 1, deck_y + 8, z, palette.air);
        }
    }

    // 2. 双层渡口亭（错开中心甲板，位于北侧桥头，含 bronze_bell 与航标灯笼）。
    let (px, pz) = (ax - 2, az - 2);
    for (ox, oz) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
        for y in (deck_y + 1)..=(deck_y + 6) {
            out.set(Pass::Shell, [px + ox, y, pz + oz], pier_mat, true);
        }
    }
    for oz in 0..=2i64 {
        for ox in 0..=2i64 {
            out.set(
                Pass::Shell,
                [px + ox, deck_y + 4, pz + oz],
                palette.planks,
                true,
            );
            out.set(
                Pass::Shell,
                [px + ox, deck_y + 7, pz + oz],
                palette.huts.plank_slab,
                true,
            );
        }
    }
    out.set(
        Pass::Fixtures,
        [px + 1, deck_y + 6, pz + 1],
        palette.bell,
        true,
    );
    out.set(
        Pass::Fixtures,
        [px + 2, deck_y + 3, pz + 2],
        palette.huts.lantern_hanging,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 3, deck_y + 2, az + 3],
        palette.huts.lantern_hanging,
        true,
    );
    out.set(
        Pass::Shell,
        [ax + 3, deck_y + 1, az + 3],
        palette.fence,
        true,
    );

    // 3. 弧形木板栈道 + 跨河木拱桥（所有桥墩均落底至河床）。
    let span = 12i64;
    let half = span / 2;
    let bz = az + 3;
    for dx in -half..=half {
        let arch = arch_curve_y(dx + half, span, 3);
        let x = ax + dx;
        let y = deck_y + arch;
        for w in 0..=1i64 {
            out.set(Pass::Shell, [x, y, bz + w], palette.planks, true);
            out.clear_col(x, y + 1, y + 3, bz + w, palette.air);
        }
        out.set(Pass::Shell, [x, y + 1, bz - 1], palette.fence, true);
        if dx.abs() == half || dx == 0 {
            let bed = height.surface(seed, x, bz).min(SEA_LEVEL - 1) - 1;
            for py in bed.max(1)..y {
                out.set(Pass::Foundation, [x, py, bz], pier_mat, false);
                out.set(Pass::Foundation, [x, py, bz + 1], pier_mat, false);
            }
        }
    }

    // 4. 两条错落渔渡小码头（适配船只停靠）。
    for (dir_x, start_z) in [(-4i64, az - 1), (4i64, az + 1)] {
        for step in 0..=4i64 {
            let x = ax + dir_x + dir_x.signum() * step;
            out.set(Pass::Shell, [x, deck_y, start_z], palette.planks, true);
            out.set(Pass::Shell, [x, deck_y, start_z + 1], palette.planks, true);
            if step == 4 {
                out.fill_col_to_ground(seed, height, x, start_z, deck_y - 1, pier_mat);
                out.fill_col_to_ground(seed, height, x, start_z + 1, deck_y - 1, pier_mat);
                out.set(Pass::Shell, [x, deck_y + 1, start_z], palette.fence, true);
                out.set(
                    Pass::Fixtures,
                    [x, deck_y + 2, start_z],
                    palette.huts.lantern_hanging,
                    true,
                );
            }
        }
    }

    // 5. 主干道路与临水桩基建筑。
    rasterize_roads(
        seed,
        &plan.roads,
        height,
        palette,
        palette.planks,
        palette.huts.plank_stairs,
        palette.planks,
        pier_mat,
        out,
    );
    let style = HouseStyle {
        wall: theme.wall_primary,
        corner: pier_mat,
        roof: palette.planks,
        trim: palette.huts.plank_slab,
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
            Some(FoundationPolicy::StiltsAndPiers),
            style,
            height,
            palette,
            out,
        );
    }
}
