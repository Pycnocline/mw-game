//! 村庄四类 `mw-village` 行当工坊与 `7×7` 平坦货场坪构建器。
//!
//! 农夫（`Tag::FarmPlot` 灌溉土渠与野花）、石匠（石楼梯/半砖样板台 + 工作台）、
//! 铁匠（熔炉 + 铸造床 + 煤块 + 排烟石囱）、行商（彩布遮棚 + 木桌 + 箱子）与货场。

use super::buildings::{door_slot, HouseStyle};
use super::VillageOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::Plot;

/// 农夫院落：泥土床 + 灌溉真实 `water` 水渠 + 木栅栏与净空门 + 野花 + 工作台。
pub(crate) fn build_farmer(plot: &Plot, palette: &BlockPalette, out: &mut VillageOutput) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    let (door, [fdx, fdz]) = door_slot(plot);
    let flowers = [
        palette.villages.bloom_gold,
        palette.villages.flower_blue,
        palette.villages.bloom_white,
    ];
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let edge = x == r.min_x || x == r.max_x || z == r.min_z || z == r.max_z;
            let base = if edge {
                palette.cobble
            } else {
                palette.villages.dirt
            };
            out.set(Pass::Foundation, [x, fy, z], base, true);
            out.clear_col(x, fy + 1, fy + 3, z, palette.air);
            if edge && !(x == door[0] && z == door[2]) {
                out.set(Pass::Shell, [x, fy + 1, z], palette.fence, true);
            } else if !edge && (x + z).rem_euclid(3) == 0 {
                let fl = flowers[((x - r.min_x) + (z - r.min_z)) as usize % flowers.len()];
                out.set(Pass::Fixtures, [x, fy + 1, z], fl, false);
            }
        }
    }
    let mid_x = (r.min_x + r.max_x).div_euclid(2);
    for z in (r.min_z + 1)..r.max_z {
        out.set(Pass::Shell, [mid_x, fy, z], palette.huts.water, true);
        out.clear_col(mid_x, fy + 1, fy + 2, z, palette.air);
    }
    out.clear_col(door[0] + fdx, fy + 1, fy + 2, door[2] + fdz, palette.air);
    let ws = plot
        .workstation_pos
        .unwrap_or([r.min_x + 1, fy + 1, r.min_z + 1]);
    out.set(Pass::Fixtures, ws, palette.workbench, true);
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 2, r.max_z - 1],
        palette.lantern,
        true,
    );
}

/// 石匠院落：圆石铺地 + 四角立柱遮棚 + `stone_stairs`/`stone_slab` 样板台 + 工作台。
pub(crate) fn build_mason(
    plot: &Plot,
    style: HouseStyle,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let corner = (x == r.min_x || x == r.max_x) && (z == r.min_z || z == r.max_z);
            out.set(Pass::Foundation, [x, fy, z], palette.cobble, true);
            out.clear_col(x, fy + 1, fy + 4, z, palette.air);
            if corner {
                for y in (fy + 1)..=(fy + 3) {
                    out.set(Pass::Shell, [x, y, z], style.corner, true);
                }
            }
            out.set(Pass::Shell, [x, fy + 4, z], style.trim, true);
        }
    }
    let ws = plot
        .workstation_pos
        .unwrap_or([r.min_x + 2, fy + 1, r.min_z + 2]);
    out.set(Pass::Fixtures, ws, palette.workbench, true);
    out.set(
        Pass::Fixtures,
        [r.min_x + 1, fy + 1, r.max_z - 1],
        palette.villages.stone_stairs,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.min_x + 2, fy + 1, r.max_z - 1],
        palette.huts.stone_slab,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.max_z - 1],
        palette.lantern,
        true,
    );
}

/// 铁匠锻棚：敞开式石棚 + `furnace` + `casting_bed` + `coal_block` + 排烟石囱。
pub(crate) fn build_smith(
    plot: &Plot,
    style: HouseStyle,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let corner = (x == r.min_x || x == r.max_x) && (z == r.min_z || z == r.max_z);
            out.set(Pass::Foundation, [x, fy, z], palette.cobble, true);
            out.clear_col(x, fy + 1, fy + 4, z, palette.air);
            if corner {
                for y in (fy + 1)..=(fy + 3) {
                    out.set(Pass::Shell, [x, y, z], palette.cobble, true);
                }
            }
            out.set(Pass::Shell, [x, fy + 4, z], style.roof, true);
        }
    }
    let ws = plot
        .workstation_pos
        .unwrap_or([r.min_x + 2, fy + 1, r.min_z + 2]);
    out.fire(ws, palette.furnace);
    out.set(
        Pass::Fixtures,
        [r.min_x + 1, fy + 1, r.min_z + 1],
        palette.huts.casting_bed,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.min_z + 1],
        palette.huts.coal_block,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.max_z - 1],
        palette.lantern,
        true,
    );
    for y in (fy + 5)..=(fy + 6) {
        out.set(Pass::Shell, [ws[0], y, ws[2]], palette.cobble, true);
    }
}

/// 行商彩布摊位：`cloth_white`/`cloth_orange`/`cloth_blue` 遮棚 + 木桌 + 箱子。
pub(crate) fn build_peddler(
    plot: &Plot,
    idx: usize,
    palette: &BlockPalette,
    out: &mut VillageOutput,
) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    let cloths = [
        palette.huts.cloth_white,
        palette.huts.cloth_orange,
        palette.villages.cloth_blue,
    ];
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            let corner = (x == r.min_x || x == r.max_x) && (z == r.min_z || z == r.max_z);
            out.set(Pass::Foundation, [x, fy, z], palette.planks, true);
            out.clear_col(x, fy + 1, fy + 3, z, palette.air);
            if corner {
                for y in (fy + 1)..=(fy + 2) {
                    out.set(Pass::Shell, [x, y, z], palette.fence, true);
                }
            }
            let c = cloths[((x - r.min_x) as usize + idx) % cloths.len()];
            out.set(Pass::Shell, [x, fy + 3, z], c, true);
        }
    }
    let ws = plot
        .workstation_pos
        .unwrap_or([r.min_x + 2, fy + 1, r.min_z + 2]);
    out.set(Pass::Fixtures, ws, palette.huts.table, true);
    out.set(
        Pass::Fixtures,
        [r.max_x - 1, fy + 1, r.min_z + 1],
        palette.chest,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.min_x + 1, fy + 2, r.max_z - 1],
        palette.huts.lantern_hanging,
        true,
    );
}

/// 平坦 `7×7` 货场坪（边缘置货箱与灯笼，中央保持宽敞平坦）。
pub(crate) fn build_cargo_yard(plot: &Plot, palette: &BlockPalette, out: &mut VillageOutput) {
    let r = plot.rect();
    let fy = plot.frontage_y;
    for z in r.min_z..=r.max_z {
        for x in r.min_x..=r.max_x {
            out.set(Pass::Foundation, [x, fy, z], palette.cobble, true);
            out.clear_col(x, fy + 1, fy + 4, z, palette.air);
        }
    }
    out.set(
        Pass::Fixtures,
        [r.min_x, fy + 1, r.min_z],
        palette.planks,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.min_x + 1, fy + 1, r.min_z],
        palette.chest,
        true,
    );
    out.set(
        Pass::Fixtures,
        [r.max_x, fy + 1, r.min_z],
        palette.lantern,
        true,
    );
}
