//! 绿洲环井集市（`village_oasis_ringwell`）。
//!
//! 特点：主动开凿下沉绿洲环井（真实 `water`）、外圈绿荫草带与野花、
//! 向心放射彩布遮荫窄巷（`cloth_white`/`cloth_orange`/`cloth_blue`）、蓄水塔与青铜市钟。

use super::buildings::{build_plot, rasterize_roads, HouseStyle};
use super::VillageOutput;
use crate::foundation::FoundationPolicy;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{PlotZone, SettlementPlan};
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 构建绿洲环井集市的开凿水环、彩布遮荫廊、蓄水塔与集市建筑。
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
    let sand_wall = palette.huts.sandstone;

    // 1. 下沉绿洲水环（[ax, ay, az] 严格对齐 MarkerKind::OasisPool）。
    for dz in -4..=4i64 {
        for dx in -4..=4i64 {
            let d2 = dx * dx + dz * dz;
            if d2 > 20 {
                continue;
            }
            let (x, z) = (ax + dx, az + dz);
            out.fill_col_to_ground(seed, height, x, z, ay - 2, sand_wall);
            out.set(Pass::Foundation, [x, ay - 1, z], palette.huts.clay, true);
            out.clear_col(x, ay + 1, ay + 5, z, palette.air);
            if d2 <= 6 {
                out.set(Pass::Shell, [x, ay, z], palette.huts.water, true);
            } else if d2 <= 13 {
                out.set(Pass::Foundation, [x, ay, z], palette.villages.grass, true);
                if (dx + dz).rem_euclid(3) == 0 {
                    out.set(
                        Pass::Fixtures,
                        [x, ay + 1, z],
                        palette.villages.bloom_white,
                        false,
                    );
                }
            } else {
                out.set(Pass::Foundation, [x, ay, z], sand_wall, true);
            }
        }
    }
    // 绿洲椰荫小树与市钟。
    for (tx, tz) in [(ax - 3, az - 2), (ax + 3, az + 2)] {
        for y in (ay + 1)..=(ay + 4) {
            out.set(Pass::Shell, [tx, y, tz], palette.huts.log, true);
        }
        for dz in -1..=1i64 {
            for dx in -1..=1i64 {
                out.set(
                    Pass::Shell,
                    [tx + dx, ay + 5, tz + dz],
                    palette.villages.leaves,
                    false,
                );
            }
        }
    }
    out.set(Pass::Shell, [ax + 3, ay + 1, az - 1], palette.fence, true);
    out.set(Pass::Fixtures, [ax + 3, ay + 2, az - 1], palette.bell, true);

    // 2. 向心放射彩布遮荫天幕。
    let cloths = [
        palette.huts.cloth_white,
        palette.huts.cloth_orange,
        palette.villages.cloth_blue,
    ];
    for rt in &plan.roads {
        let [x, y, z] = rt.pos;
        let dx = x - ax;
        let dz = z - az;
        let dist2 = dx * dx + dz * dz;
        if dist2 <= 22 * 22 && (dx.abs() + dz.abs()).rem_euclid(2) == 0 {
            let c = cloths[(dx.abs() + dz.abs()) as usize % cloths.len()];
            out.set(Pass::Shell, [x, y + 4, z], c, false);
        }
    }
    rasterize_roads(
        seed,
        &plan.roads,
        height,
        palette,
        sand_wall,
        palette.huts.cobble_slab,
        palette.planks,
        sand_wall,
        out,
    );

    // 3. 砂岩蓄水塔地标（顶部真实储水池 + 木梯）。
    let (wx, wz) = (ax - 5, az - 5);
    for oz in 0..=2i64 {
        for ox in 0..=2i64 {
            let (x, z) = (wx + ox, wz + oz);
            out.fill_col_to_ground(seed, height, x, z, ay, sand_wall);
            for y in (ay + 1)..=(ay + 6) {
                let wall = ox == 0 || ox == 2 || oz == 0 || oz == 2 || y <= ay + 4;
                if wall {
                    out.set(Pass::Shell, [x, y, z], sand_wall, true);
                }
            }
            out.set(Pass::Shell, [x, ay + 7, z], palette.huts.cloth_white, true);
        }
    }
    out.set(
        Pass::Shell,
        [wx + 1, ay + 5, wz + 1],
        palette.huts.water,
        true,
    );
    out.set(
        Pass::Shell,
        [wx + 1, ay + 6, wz + 1],
        palette.huts.water,
        true,
    );
    for y in (ay + 1)..=(ay + 6) {
        out.set(
            Pass::Fixtures,
            [wx + 1, y, wz + 3],
            palette.huts.ladder,
            true,
        );
    }
    out.set(Pass::Fixtures, [wx, ay + 4, wz + 3], palette.lantern, true);

    // 4. 砂岩平顶与彩布遮棚建筑。
    let style = HouseStyle {
        wall: sand_wall,
        corner: palette.huts.red_sand,
        roof: palette.huts.cloth_orange,
        trim: sand_wall,
        floor: sand_wall,
        dome: false,
        cloth_awning: true,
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
            Some(FoundationPolicy::SlabOnGrade),
            style,
            height,
            palette,
            out,
        );
    }
}
