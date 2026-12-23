//! 悬链浮空吊塔生成实现（仅 `r >= 400` 出现）。

use super::{TowerOutput, TowerParams};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 将悬高钳位在安全世界高度区间内，保证倒锥塔体顶部不超过 `y = 246`。
pub(super) fn clamped_hover(anchor_y: i64, raw_hover: i16) -> i64 {
    let max_hover = (246 - anchor_y - 20).max(16);
    i64::from(raw_hover).clamp(16, max_hover)
}

/// 在两点间绘制纯整数斜拉锚链柱（复用 `iron_block` / `deep_stone` / `fence_wood`）。
fn emit_chain(
    out: &mut TowerOutput,
    from: [i64; 3],
    to: [i64; 3],
    iron: mw_world::BlockId,
    deep: mw_world::BlockId,
    fence: mw_world::BlockId,
) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    let steps = dx.abs().max(dy.abs()).max(dz.abs()).max(1);
    for t in 0..=steps {
        let x = from[0] + dx * t / steps;
        let y = from[1] + dy * t / steps;
        let z = from[2] + dz * t / steps;
        let mat = match t.rem_euclid(3) {
            0 => iron,
            1 => deep,
            _ => fence,
        };
        out.set(Pass::Shell, [x, y, z], mat, true);
    }
}

/// 悬链浮空吊塔：4 座 `7×7` 实心落底地锚 + 斜拉锚链 + `13×13×20` 倒锥浮空塔 + 彩布风帆 + 顶层双宝箱。
pub(super) fn build_chain_skywatch(
    seed: i64,
    site: &PlannedSite,
    p: TowerParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut TowerOutput,
) {
    let m = &palette.towers;
    let [ax, ay, az] = site.anchor;
    let hover = clamped_hover(ay, p.main_h);
    let body_base = ay + hover;

    // 1. 四座厚重石墩地锚（每座 7×7，全部列实心落底至地表）。
    let anchors: [(i64, i64); 4] = [(-12, -12), (12, -12), (-12, 12), (12, 12)];
    for &(ox, oz) in &anchors {
        let (cx, cz) = (ax + ox, az + oz);
        let top_y = ay + 4;
        for dz in -3..=3i64 {
            for dx in -3..=3i64 {
                let mat = if dx.abs() == 3 || dz.abs() == 3 {
                    m.deep_stone
                } else {
                    m.stone
                };
                out.fill_col_to_ground(seed, height, [cx + dx, cz + dz], top_y, mat);
            }
        }
        out.set(Pass::Shell, [cx, top_y + 1, cz], m.iron_block, true);
        out.set(Pass::Fixtures, [cx, top_y + 2, cz], m.lantern_hanging, true);
        // 斜拉锚链连接地锚顶部与倒锥浮空塔腰部。
        emit_chain(
            out,
            [cx, top_y + 1, cz],
            [ax + ox.signum() * 5, body_base + 11, az + oz.signum() * 5],
            m.iron_block,
            m.deep_stone,
            m.fence,
        );
    }

    // 2. 中央竖直登塔缆索与木梯（无需飞行道具也可沿锚柱/竖梯直达塔底检修台）。
    out.fill_col_to_ground(seed, height, [ax, az], body_base, m.deep_stone);
    for wy in ay..=body_base {
        out.set(Pass::Fixtures, [ax, wy, az + 1], m.ladder, true);
    }

    // 3. 倒锥浮空观测塔体（高 20，顶面 13×13，底部渐收至 3×3）。
    for dy in 0..20i64 {
        let wy = body_base + dy;
        let hw = (1 + (dy * 5) / 14).min(6);
        for dz in -hw..=hw {
            for dx in -hw..=hw {
                let edge = dx.abs() == hw || dz.abs() == hw;
                let corner = dx.abs() == hw && dz.abs() == hw;
                if dy == 0 || dy == 14 || edge {
                    let mat = if dy == 0 {
                        m.iron_block
                    } else if corner {
                        m.deep_stone
                    } else if dy >= 15 {
                        m.glass
                    } else if dy == 14 {
                        m.planks
                    } else {
                        m.cobble
                    };
                    out.set(Pass::Shell, [ax + dx, wy, az + dz], mat, false);
                } else {
                    out.set(Pass::Excavate, [ax + dx, wy, az + dz], palette.air, true);
                }
            }
        }
        // 内部竖梯直通顶层观测甲板。
        out.set(Pass::Fixtures, [ax, wy, az + 1], m.ladder, true);
    }

    // 4. 塔底断链检修台（活板门 + 栏杆）。
    for dz in -2..=2i64 {
        for dx in -2..=2i64 {
            if dx == 1 && dz == 1 {
                out.set(
                    Pass::Foundation,
                    [ax + 1, body_base - 1, az + 1],
                    m.hatch,
                    true,
                );
            } else {
                out.set(
                    Pass::Foundation,
                    [ax + dx, body_base - 1, az + dz],
                    m.planks,
                    true,
                );
            }
            if dx.abs() == 2 || dz.abs() == 2 {
                out.set(Pass::Fixtures, [ax + dx, body_base, az + dz], m.fence, true);
            }
        }
    }

    // 5. 两侧彩布风帆（`cloth_blue` / `cloth_red`）。
    let sail_y = body_base + 12;
    for dy in 0..6i64 {
        for dist in 7..=9i64 {
            out.set(
                Pass::Shell,
                [ax - dist, sail_y + dy, az],
                m.cloth_blue,
                true,
            );
            out.set(Pass::Shell, [ax + dist, sail_y + dy, az], m.cloth_red, true);
        }
    }

    // 6. 顶层双宝箱、稀有矿储块与信标灯笼。
    let top_y = body_base + 19;
    for dz in -5..=5i64 {
        for dx in -5..=5i64 {
            if !(dx == 0 && dz == 1) {
                out.set(
                    Pass::Foundation,
                    [ax + dx, top_y, az + dz],
                    m.stone_slab,
                    true,
                );
            }
        }
    }
    out.set(Pass::Fixtures, [ax - 2, top_y + 1, az - 2], m.chest, true);
    out.set(Pass::Fixtures, [ax + 2, top_y + 1, az - 2], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax - 3, top_y + 1, az + 2],
        m.ore_quartz,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 3, top_y + 1, az + 2],
        m.ore_nickel,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax, top_y + 1, az - 4],
        m.lantern_hanging,
        true,
    );
}
