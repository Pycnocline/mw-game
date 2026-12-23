//! 跨谷石拱门楼塔与玄武岩地热排汽尖塔生成实现。

use super::{TowerOutput, TowerParams};
use crate::grammar::{arch_curve_y, ring_points, spiral_stair_steps};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 跨谷石拱门楼塔（跨度 `18..=34`，宽 `7`，双塔 `H = 22..=32`）。
pub(super) fn build_canyon_viaduct(
    seed: i64,
    site: &PlannedSite,
    p: TowerParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut TowerOutput,
) {
    let m = &palette.towers;
    let [ax, ay, az] = site.anchor;
    let hs = i64::from(p.half_span);
    let h = i64::from(p.main_h).min(site.bounds[1][1] - ay - 1).max(18);
    let deck_y = ay + h / 2;
    let to_w = |u: i64, v: i64, y: i64| {
        if p.along_z {
            [ax + v, y, az + u]
        } else {
            [ax + u, y, az + v]
        }
    };

    // 1. 双侧厚墩石塔（全部列实心落底至地表，杜绝悬空拱墩）。
    for side in [-1i64, 1] {
        let cu = side * hs;
        for u in (cu - 3)..=(cu + 3) {
            for v in -3..=3i64 {
                let p0 = to_w(u, v, ay);
                out.fill_col_to_ground(seed, height, [p0[0], p0[2]], ay + 1, m.stone);
            }
        }
        for dy in 2..=(h - 1) {
            let wy = ay + dy;
            for u in (cu - 3)..=(cu + 3) {
                for v in -3..=3i64 {
                    let edge = (u - cu).abs() == 3 || v.abs() == 3;
                    let arch_door = dy > deck_y - ay
                        && dy <= deck_y - ay + 4
                        && (u - cu).abs() == 3
                        && v.abs() <= 1;
                    if arch_door {
                        out.set(Pass::Excavate, to_w(u, v, wy), palette.air, true);
                    } else if edge {
                        let mat = if (u - cu).abs() == 3 && v.abs() == 3 {
                            m.deep_stone
                        } else {
                            m.cobble
                        };
                        out.set(Pass::Shell, to_w(u, v, wy), mat, false);
                    } else {
                        out.set(Pass::Excavate, to_w(u, v, wy), palette.air, true);
                    }
                }
            }
            // 内部竖梯连接地面、检修栈道、桥面与塔顶垛口。
            out.set(Pass::Fixtures, to_w(cu, -2, wy), m.ladder, true);
        }
        // 塔顶平台与露天垛口 + 灯笼。
        let top_y = ay + h;
        for u in (cu - 3)..=(cu + 3) {
            for v in -3..=3i64 {
                out.set(Pass::Foundation, to_w(u, v, top_y), m.stone_slab, true);
                let edge = (u - cu).abs() == 3 || v.abs() == 3;
                if edge && (u + v).rem_euclid(2) == 0 {
                    out.set(Pass::Shell, to_w(u, v, top_y + 1), m.deep_stone, true);
                }
            }
        }
        out.set(Pass::Excavate, to_w(cu, -2, top_y), palette.air, true);
        out.set(Pass::Fixtures, to_w(cu, -2, top_y), m.ladder, true);
        out.set(
            Pass::Fixtures,
            to_w(cu, 0, top_y + 1),
            m.lantern_hanging,
            true,
        );
    }

    // 2. 双层抛物石拱 + 上层桥面（含一处可由下层检修道绕过的塌陷缺口）。
    let span = 2 * hs - 5;
    let u_start = -hs + 3;
    let rise_up = (deck_y - ay - 2).max(4);
    let rise_lo = (rise_up - 4).max(2);
    let cat_y = ay + 4;
    for i in 0..span {
        let u = u_start + i;
        let yu = ay + 1 + arch_curve_y(i, span, rise_up);
        let yl = ay + arch_curve_y(i, span, rise_lo);
        let collapsed = u == 1 || u == 2;
        for v in -3..=3i64 {
            let rim = v.abs() == 3;
            out.set(Pass::Shell, to_w(u, v, yu), m.stone, false);
            if rim {
                out.set(Pass::Shell, to_w(u, v, yl), m.deep_stone, false);
            }
            if !collapsed || rim {
                out.set(Pass::Foundation, to_w(u, v, deck_y), m.cobble, true);
            } else {
                out.set(Pass::Excavate, to_w(u, v, deck_y), palette.air, true);
            }
            if rim {
                out.set(Pass::Shell, to_w(u, v, deck_y + 1), m.cobble_slab, true);
                if i.rem_euclid(4) == 0 {
                    out.set(Pass::Fixtures, to_w(u, v, deck_y + 2), m.lantern, true);
                }
            }
        }
        // 下层拱腹悬挂维修栈道（`hatch_wood` + `fence_wood`）。
        for v in -1..=1i64 {
            out.set(Pass::Foundation, to_w(u, v, cat_y), m.hatch, true);
        }
        out.set(Pass::Fixtures, to_w(u, -2, cat_y + 1), m.fence, true);
        out.set(Pass::Fixtures, to_w(u, 2, cat_y + 1), m.fence, true);
        for y in (cat_y + 1)..=yu {
            if i.rem_euclid(5) == 0 {
                out.set(Pass::Shell, to_w(u, -2, y), m.fence, true);
                out.set(Pass::Shell, to_w(u, 2, y), m.fence, true);
            }
        }
    }

    // 3. 桥底悬吊密室箱（由下层维修栈道直达）。
    out.set(Pass::Foundation, to_w(0, 0, cat_y - 1), m.planks, true);
    out.set(Pass::Fixtures, to_w(0, 0, cat_y + 1), m.chest, true);
    out.set(
        Pass::Fixtures,
        to_w(0, 1, cat_y + 2),
        m.lantern_hanging,
        true,
    );
}

/// 玄武岩地热排汽尖塔（`11×11` 基座，`H = 24..=36`）：玄武岩锥形烟囱 + 玻璃密封熔岩裂隙 + 冷却水池。
pub(super) fn build_geothermal_spire(
    seed: i64,
    site: &PlannedSite,
    p: TowerParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut TowerOutput,
) {
    let m = &palette.towers;
    let [ax, ay, az] = site.anchor;
    let h = i64::from(p.main_h).min(site.bounds[1][1] - ay - 1).max(20);

    // 1. 基座落底 + 地下浅热泉熔岩井（边缘石封，防误坠）。
    for &[dx, dz] in &ring_points(5, 6, false) {
        out.fill_col_to_ground(
            seed,
            height,
            [ax + i64::from(dx), az + i64::from(dz)],
            ay,
            m.cooled_basalt,
        );
    }
    for dz in -1..=1i64 {
        for dx in -1..=1i64 {
            out.set(
                Pass::Foundation,
                [ax + dx, ay - 2, az + dz],
                m.deep_stone,
                true,
            );
            out.set(Pass::Fixtures, [ax + dx, ay - 1, az + dz], m.lava, true);
            out.set(Pass::Foundation, [ax + dx, ay, az + dz], m.glass, true);
        }
    }

    // 2. 锥形烟囱塔壁 + 螺旋 `slag_bloom` 与玻璃密封熔岩暗窗。
    for dy in 1..=h {
        let wy = ay + dy;
        let r = if dy < h / 3 {
            5
        } else if dy < (2 * h) / 3 {
            4
        } else if dy < h - 3 {
            3
        } else {
            2
        };
        for &[dx, dz] in &ring_points(r, r + 1, false) {
            out.set(
                Pass::Excavate,
                [ax + i64::from(dx), wy, az + i64::from(dz)],
                palette.air,
                true,
            );
        }
        let ring = ring_points(r, 1, false);
        for (idx, &[dx, dz]) in ring.iter().enumerate() {
            let (wx, wz) = (ax + i64::from(dx), az + i64::from(dz));
            if dy <= 3 && dz >= r - 1 && dx.abs() <= 1 {
                continue;
            }
            let spiral_hit = ((idx as i64) - dy).rem_euclid(ring.len().max(1) as i64) == 0;
            let mat = if spiral_hit && dy >= 4 && dy <= h - 4 {
                if dy.rem_euclid(3) == 0 {
                    // 玻璃暗窗透出炽光：外层放玻璃、内层贴熔岩（若 r >= 3）。
                    let ix = dx - dx.signum();
                    let iz = dz - dz.signum();
                    out.set(
                        Pass::Fixtures,
                        [ax + i64::from(ix), wy, az + i64::from(iz)],
                        m.lava,
                        true,
                    );
                    m.glass
                } else {
                    m.slag_bloom
                }
            } else if dy.rem_euclid(4) == 0 {
                m.deep_stone
            } else {
                m.cooled_basalt
            };
            out.set(Pass::Shell, [wx, wy, wz], mat, false);
        }
    }

    // 3. 螺旋检修阶直通顶层。
    for [lx, ly, lz] in spiral_stair_steps([0, 1, 0], 2, 2, (h - 2) as i16) {
        out.set(
            Pass::Foundation,
            [ax + i64::from(lx), ay + i64::from(ly), az + i64::from(lz)],
            m.stone_slab,
            true,
        );
    }

    // 4. 层间冷却水池休息点与宝箱。
    let rest_y = ay + h / 2;
    for dz in -1..=1i64 {
        for dx in -2..=2i64 {
            out.set(
                Pass::Foundation,
                [ax + dx, rest_y - 1, az + dz],
                m.cooled_basalt,
                true,
            );
        }
    }
    out.set(Pass::Fixtures, [ax - 1, rest_y, az], m.water, true);
    out.set(Pass::Fixtures, [ax, rest_y, az], m.water, true);
    out.set(Pass::Fixtures, [ax + 2, rest_y, az], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax + 2, rest_y + 1, az + 1],
        m.lantern,
        true,
    );

    // 5. 顶层稀有矿储块（冰火反差视觉焦点）。
    let rim_y = ay + h;
    for (i, (ox, oz)) in [(-2, 0), (2, 0), (0, -2), (0, 2)].into_iter().enumerate() {
        let ore = match i {
            0 => m.ore_nickel,
            1 => m.ore_sulfur,
            2 => m.ore_quartz,
            _ => m.ore_iron,
        };
        out.set(Pass::Shell, [ax + ox, rim_y + 1, az + oz], ore, true);
    }
}
