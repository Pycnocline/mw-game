//! 悬臂烽火信号塔生成实现。

use super::{TowerOutput, TowerParams};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 悬臂烽火信号塔（`11×11` 基座，`H = 26..=38`）：厚石拱门 → 交错外挑木廊（牛腿托架）→ 铸铁火盆台。
pub(super) fn build_cantilever_beacon(
    seed: i64,
    site: &PlannedSite,
    p: TowerParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut TowerOutput,
) {
    let m = &palette.towers;
    let [ax, ay, az] = site.anchor;
    let h = i64::from(p.main_h).min(site.bounds[1][1] - ay - 2).max(20);

    // 1. 厚重石基座落底（9×9，四边下延至地形）。
    for dz in -4..=4i64 {
        for dx in -4..=4i64 {
            out.fill_col_to_ground(seed, height, [ax + dx, az + dz], ay, m.stone);
        }
    }

    // 2. 下窄上宽石木塔身（内部空心，保留完整垂直梯井）。
    for dy in 1..=(h - 2) {
        let wy = ay + dy;
        let hw: i64 = if dy < h / 3 { 3 } else { 4 };
        for dz in -hw..=hw {
            for dx in -hw..=hw {
                let edge = dx.abs() == hw || dz.abs() == hw;
                let corner = dx.abs() == hw && dz.abs() == hw;
                if edge {
                    let mat = if corner {
                        m.deep_stone
                    } else if dy < h / 3 {
                        m.cobble
                    } else {
                        m.planks
                    };
                    out.set(Pass::Shell, [ax + dx, wy, az + dz], mat, false);
                } else {
                    out.set(Pass::Excavate, [ax + dx, wy, az + dz], palette.air, true);
                }
            }
        }
        // 中层水平隔板与梯井开口。
        if dy == h / 3 || dy == (2 * h) / 3 {
            for dz in -(hw - 1)..=(hw - 1) {
                for dx in -(hw - 1)..=(hw - 1) {
                    if dx == 0 && dz == -1 {
                        out.set(Pass::Excavate, [ax + dx, wy, az + dz], palette.air, true);
                    } else {
                        out.set(Pass::Foundation, [ax + dx, wy, az + dz], m.planks, true);
                    }
                }
            }
        }
        // 内壁直通竖梯（全程可无飞行登顶）。
        out.set(Pass::Fixtures, [ax, wy, az - 1], m.ladder, true);
    }

    // 3. 南面厚石拱门（宽 3 高 4）。
    for dy in 1..=4i64 {
        let lim = if dy == 4 { 0 } else { 1 };
        for dx in -lim..=lim {
            out.set(
                Pass::Excavate,
                [ax + dx, ay + dy, az + 3],
                palette.air,
                true,
            );
        }
    }
    for dx in -2..=2i64 {
        out.set(Pass::Shell, [ax + dx, ay + 5, az + 3], m.deep_stone, false);
    }

    // 4. 交错悬臂外挑木廊（逐级补齐牛腿托架，绝无无支撑悬空块）。
    let dirs: [(i64, i64, i64); 4] = [
        (0, -1, h / 2),
        (1, 0, h / 2 + 4),
        (0, 1, (2 * h) / 3 + 2),
        (-1, 0, h - 5),
    ];
    for (sx, sz, ly) in dirs {
        if ly <= 4 || ly >= h - 1 {
            continue;
        }
        let wy = ay + ly;
        let hw = if ly < h / 3 { 3 } else { 4 };
        for ov in 1..=2i64 {
            for t in -2..=2i64 {
                let (wx, wz) = if sx != 0 {
                    (ax + sx * (hw + ov), az + t)
                } else {
                    (ax + t, az + sz * (hw + ov))
                };
                out.set(Pass::Shell, [wx, wy, wz], m.planks, true);
                if ov == 2 {
                    out.set(Pass::Fixtures, [wx, wy + 1, wz], m.fence, true);
                }
                // 牛腿托架：外挑 1 格下补 1 格斜撑，外挑 2 格下补 2 格逐级托架。
                for s in 1..=ov {
                    out.set(Pass::Foundation, [wx, wy - s, wz], m.log, true);
                }
            }
        }
        // 外廊腐朽断板跳台缺口（单格水平 <= 2）。
        let (gap_x, gap_z) = if sx != 0 {
            (ax + sx * (hw + 1), az + 1)
        } else {
            (ax + 1, az + sz * (hw + 1))
        };
        out.set(Pass::Excavate, [gap_x, wy, gap_z], palette.air, true);
        // 内壁开口通往观察廊。
        let (dx, dz) = if sx != 0 {
            (ax + sx * hw, az)
        } else {
            (ax, az + sz * hw)
        };
        out.set(Pass::Excavate, [dx, wy + 1, dz], palette.air, true);
        out.set(Pass::Excavate, [dx, wy + 2, dz], palette.air, true);
    }

    // 5. 中层补给箱、木床与灯笼。
    let mid_y = ay + h / 3 + 1;
    out.set(Pass::Fixtures, [ax - 2, mid_y, az + 2], m.bed, true);
    out.set(Pass::Fixtures, [ax + 2, mid_y, az + 2], m.chest, true);
    out.set(Pass::Fixtures, [ax - 2, mid_y, az - 2], m.table, true);
    out.set(
        Pass::Fixtures,
        [ax + 2, mid_y + 1, az - 2],
        m.lantern_hanging,
        true,
    );

    // 6. 顶层铸铁火盆台（7×7 + 信号旗灯笼）。
    let top_y = ay + h - 1;
    for dz in -4..=4i64 {
        for dx in -4..=4i64 {
            let edge = dx.abs() == 4 || dz.abs() == 4;
            let mat = if dx.abs() == 4 && dz.abs() == 4 {
                m.iron_block
            } else if dx.abs() <= 1 && dz.abs() <= 1 {
                m.coal_block
            } else {
                m.stone_slab
            };
            out.set(Pass::Foundation, [ax + dx, top_y, az + dz], mat, true);
            if edge && (dx + dz).rem_euclid(2) == 0 {
                out.set(Pass::Fixtures, [ax + dx, top_y + 1, az + dz], m.fence, true);
            }
        }
    }
    out.set(Pass::Excavate, [ax, top_y, az - 1], palette.air, true);
    out.set(Pass::Fixtures, [ax, top_y, az - 1], m.ladder, true);
    out.fire([ax, top_y + 1, az], m.campfire);
    for (cx, cz) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
        out.set(Pass::Fixtures, [ax + cx, top_y + 1, az + cz], m.fence, true);
        out.set(Pass::Fixtures, [ax + cx, top_y + 2, az + cz], m.fence, true);
        out.set(
            Pass::Fixtures,
            [ax + cx, top_y + 3, az + cz],
            m.lantern_hanging,
            true,
        );
    }
}
