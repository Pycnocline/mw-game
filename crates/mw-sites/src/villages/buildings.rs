//! 五类村庄共用的差异化建筑、两格木门、两格床、照明家具与四类行当工坊构建器。

use super::workshops::{build_cargo_yard, build_farmer, build_mason, build_peddler, build_smith};
use super::VillageOutput;
use crate::foundation::{build_foundation_ops, footprint_relief, FoundationPolicy};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::{Plot, PlotZone, Rot4, SettlementRoadKind, SettlementRoadTile};
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::terrain::HeightSource;

/// 建筑材质与屋顶风格参数。
#[derive(Clone, Copy, Debug)]
pub(crate) struct HouseStyle {
    /// 墙体主材。
    pub wall: BlockId,
    /// 墙角柱材。
    pub corner: BlockId,
    /// 屋顶材。
    pub roof: BlockId,
    /// 屋顶边檐半砖/辅材。
    pub trim: BlockId,
    /// 地板材。
    pub floor: BlockId,
    /// 是否使用穹顶式屋顶（冻原半地穴）。
    pub dome: bool,
    /// 是否使用彩布遮棚（绿洲）。
    pub cloth_awning: bool,
    /// 屋高（室内净空高度，通常 3 或 4）。
    pub wall_h: i64,
}

/// 门坐标与外侧净空方向。
pub(crate) fn door_slot(plot: &Plot) -> ([i64; 3], [i64; 2]) {
    let r = plot.rect();
    let mid_x = (r.min_x + r.max_x).div_euclid(2);
    let mid_z = (r.min_z + r.max_z).div_euclid(2);
    let fy = plot.frontage_y;
    match plot.rot {
        Rot4::R0 => ([mid_x, fy + 1, r.min_z], [0, -1]),
        Rot4::R90 => ([r.max_x, fy + 1, mid_z], [1, 0]),
        Rot4::R180 => ([mid_x, fy + 1, r.max_z], [0, 1]),
        Rot4::R270 => ([r.min_x, fy + 1, mid_z], [-1, 0]),
    }
}

/// 将顺坡道路格按村庄主题材质铺设，并对悬空路段补齐落底桩柱。
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_roads(
    seed: i64,
    roads: &[SettlementRoadTile],
    height: &dyn HeightSource,
    palette: &BlockPalette,
    path_block: BlockId,
    step_block: BlockId,
    board_block: BlockId,
    pier_block: BlockId,
    out: &mut VillageOutput,
) {
    for rt in roads {
        let [x, y, z] = rt.pos;
        let block = match rt.kind {
            SettlementRoadKind::Boardwalk => board_block,
            SettlementRoadKind::Stepped => step_block,
            SettlementRoadKind::Path => path_block,
        };
        let surf = height.surface(seed, x, z);
        if y > surf + 1 {
            out.fill_col_to_ground(seed, height, x, z, y - 1, pier_block);
        }
        out.set(Pass::Foundation, [x, y, z], block, true);
        out.clear_col(x, y + 1, y + 3, z, palette.air);
    }
}

/// 按地块功能分区构建完整建筑或工坊，并保证地基策略独立自适应。
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_plot(
    seed: i64,
    plot: &Plot,
    idx: usize,
    biome: Biome,
    policy_override: Option<FoundationPolicy>,
    style: HouseStyle,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    let (_, _, dh, wp) = footprint_relief(seed, height, r.min_x, r.min_z, r.max_x, r.max_z);
    let policy = policy_override.unwrap_or_else(|| FoundationPolicy::select(dh, wp, biome, false));
    for op in build_foundation_ops(
        seed,
        policy,
        biome,
        [r.min_x, r.min_z, r.max_x, r.max_z],
        fy,
        height,
        palette,
        &[],
    ) {
        out.set(op.pass, op.world, op.block, false);
    }
    match plot.zone {
        PlotZone::Anchor => {}
        PlotZone::Home => build_home(plot, idx, style, palette, out),
        PlotZone::Farmer => build_farmer(plot, palette, out),
        PlotZone::Mason => build_mason(plot, style, palette, out),
        PlotZone::Smith => build_smith(plot, style, palette, out),
        PlotZone::Peddler => build_peddler(plot, idx, palette, out),
        PlotZone::CargoYard => build_cargo_yard(plot, palette, out),
    }
}

fn build_home(
    plot: &Plot,
    idx: usize,
    style: HouseStyle,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    let wh = style.wall_h + (idx % 2) as i64;
    let (door, [fdx, fdz]) = door_slot(plot);
    // 地板与室内空气清空。
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            out.set(Pass::Foundation, [x, fy, z], style.floor, true);
            out.clear_col(x, fy + 1, fy + wh, z, palette.air);
        }
    }
    // 墙体、角柱与窗户。
    for y in (fy + 1)..=(fy + wh) {
        for z in r.min_z..=r.max_z {
            for x in r.min_x..=r.max_x {
                let on_x = x == r.min_x || x == r.max_x;
                let on_z = z == r.min_z || z == r.max_z;
                if !(on_x || on_z) {
                    continue;
                }
                let is_door = x == door[0] && z == door[2] && y <= fy + 2;
                if is_door {
                    continue;
                }
                let corner = on_x && on_z;
                let win = y == fy + 2
                    && !corner
                    && ((x == (r.min_x + r.max_x) / 2 && (z == r.min_z || z == r.max_z))
                        || (z == (r.min_z + r.max_z) / 2 && (x == r.min_x || x == r.max_x)));
                let block = if corner {
                    style.corner
                } else if win {
                    palette.glass
                } else {
                    style.wall
                };
                out.set(Pass::Shell, [x, y, z], block, true);
            }
        }
    }
    // 两格木门 + 门前净空。
    out.set(Pass::Fixtures, door, palette.huts.door_lower, true);
    out.set(
        Pass::Fixtures,
        [door[0], door[1] + 1, door[2]],
        palette.huts.door_upper,
        true,
    );
    out.clear_col(door[0] + fdx, fy + 1, fy + 3, door[2] + fdz, palette.air);
    out.set(
        Pass::Foundation,
        [door[0] + fdx, fy, door[2] + fdz],
        style.floor,
        true,
    );
    // 差异化屋顶（穹顶 / 彩布平顶 / 人字双坡）。
    let ry = fy + wh + 1;
    let mid_x = (r.min_x + r.max_x).div_euclid(2);
    let mid_z = (r.min_z + r.max_z).div_euclid(2);
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let edge = x == r.min_x || x == r.max_x || z == r.min_z || z == r.max_z;
            if style.dome {
                out.set(
                    Pass::Shell,
                    [x, ry, z],
                    if edge { style.trim } else { style.roof },
                    true,
                );
                if !edge {
                    out.set(Pass::Shell, [x, ry + 1, z], style.roof, true);
                }
            } else if style.cloth_awning {
                let stripe = ((x - r.min_x) + idx as i64).rem_euclid(2) == 0;
                let mat = if stripe {
                    style.roof
                } else {
                    palette.huts.cloth_white
                };
                out.set(
                    Pass::Shell,
                    [x, ry, z],
                    if edge { style.trim } else { mat },
                    true,
                );
            } else {
                let dist = (x - mid_x).abs().min((z - mid_z).abs());
                let roof_y = ry + dist.min(2);
                let mat = if edge { style.trim } else { style.roof };
                out.set(Pass::Shell, [x, ry, z], mat, true);
                if roof_y > ry {
                    out.set(Pass::Shell, [x, roof_y, z], style.roof, true);
                }
            }
        }
    }
    // 两格床（bed 精确对齐 plot.bed_pos，bed_head 紧邻且不覆盖门/墙）。
    let bed = plot.bed_pos.unwrap_or([mid_x, fy + 1, mid_z]);
    out.set(Pass::Fixtures, bed, palette.huts.bed, true);
    let head = [
        if bed[0] + 1 < r.max_x {
            bed[0] + 1
        } else {
            bed[0] - 1
        },
        bed[1],
        bed[2],
    ];
    out.set(Pass::Fixtures, head, palette.villages.bed_head, true);
    // 照明与基础家具（table + chair/stool）。
    out.set(
        Pass::Fixtures,
        [r.min_x + 1, fy + 1, r.max_z - 1],
        palette.lantern,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.min_z + 1],
        palette.huts.table,
        true,
    );
    let seat = if idx % 2 == 0 {
        palette.huts.chair
    } else {
        palette.huts.stool
    };
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.min_z + 2],
        seat,
        true,
    );
    // 门外悬挂/立柱照明，便于夜晚归家辨识。
    out.set(
        Pass::Fixtures,
        [door[0] + fdx, fy + 3, door[2] + fdz],
        palette.huts.lantern_hanging,
        true,
    );
}
