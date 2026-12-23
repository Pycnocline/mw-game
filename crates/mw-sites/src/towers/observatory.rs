//! 断旋观星残塔生成实现。

use super::{TowerOutput, TowerParams};
use crate::grammar::{isqrt_i64, ring_points, spiral_stair_steps};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::HeightSource;

/// 断旋观星残塔（圆形 `13×13` 基座，`H = 30..=44`）：斜切残环 + 螺旋石阶 + 铜玻星象穹肋。
pub(super) fn build_spiral_observatory(
    seed: i64,
    site: &PlannedSite,
    p: TowerParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut TowerOutput,
) {
    let m = &palette.towers;
    let [ax, ay, az] = site.anchor;
    let h = i64::from(p.main_h).min(site.bounds[1][1] - ay - 1).max(24);
    let outer = ring_points(6, 1, false);
    let disk = ring_points(6, 7, false);

    // 1. 圆形石基落底。
    for &[dx, dz] in &disk {
        out.fill_col_to_ground(
            seed,
            height,
            [ax + i64::from(dx), az + i64::from(dz)],
            ay,
            m.stone,
        );
    }

    // 2. 圆柱环壁（上半部斜切螺旋断裂，南向留门）。
    let frac_start = (h * 5) / 8;
    for dy in 1..=(h - 5) {
        let wy = ay + dy;
        for &[dx, dz] in &disk {
            out.set(
                Pass::Excavate,
                [ax + i64::from(dx), wy, az + i64::from(dz)],
                palette.air,
                true,
            );
        }
        for &[dx, dz] in &outer {
            let (wx, wz) = (ax + i64::from(dx), az + i64::from(dz));
            if dy <= 3 && dz >= 5 && dx.abs() <= 1 {
                continue;
            }
            if dy > frac_start {
                let cut = frac_start + (i64::from(dx) + 6) + (i64::from(dz) + 6) / 2;
                let jitter = below(hash3_versioned(1, seed, 0x4F42, wx, wy, wz), 3) as i64;
                if dy > cut + jitter {
                    continue;
                }
            }
            let mat = if dy.rem_euclid(6) == 0 {
                m.deep_stone
            } else {
                m.cobble
            };
            out.set(Pass::Shell, [wx, wy, wz], mat, false);
        }
    }

    // 3. 螺旋踏步（相邻步高恒为 1）+ 内垂竖梯捷径。
    for [lx, ly, lz] in spiral_stair_steps([0, 1, 0], 3, 4, (h - 6) as i16) {
        out.set(
            Pass::Foundation,
            [ax + i64::from(lx), ay + i64::from(ly), az + i64::from(lz)],
            m.stone_slab,
            true,
        );
    }
    for dy in 1..=(h - 6) {
        out.set(Pass::Shell, [ax, ay + dy, az], m.deep_stone, false);
        out.set(Pass::Fixtures, [ax, ay + dy, az + 1], m.ladder, true);
    }

    // 4. 中层书桌与 `archive_shelf` 预留槽位（未注册时降级为 `planks` + `table`）。
    let study_y = ay + h / 2;
    for &[dx, dz] in &ring_points(3, 4, false) {
        if !(dx == 0 && dz == 1) {
            out.set(
                Pass::Foundation,
                [ax + i64::from(dx), study_y - 1, az + i64::from(dz)],
                m.planks,
                true,
            );
        }
    }
    let shelf = m.archive_shelf.unwrap_or(m.planks);
    out.set(Pass::Fixtures, [ax - 2, study_y, az - 1], shelf, true);
    out.set(Pass::Fixtures, [ax - 2, study_y + 1, az - 1], shelf, true);
    out.set(Pass::Fixtures, [ax + 2, study_y, az], m.table, true);
    out.set(Pass::Fixtures, [ax + 1, study_y, az], m.chair, true);
    out.set(Pass::Fixtures, [ax, study_y + 2, az + 2], m.lantern, true);

    // 5. 顶层观星平台与高阶宝箱。
    let deck_y = ay + h - 5;
    for &[dx, dz] in &ring_points(4, 5, false) {
        if !(dx == 0 && dz == 1) {
            out.set(
                Pass::Foundation,
                [ax + i64::from(dx), deck_y, az + i64::from(dz)],
                m.deep_stone,
                true,
            );
        }
    }
    out.set(
        Pass::Fixtures,
        [ax, deck_y + 1, az - 2],
        m.sealed_chest,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 2, deck_y + 1, az - 1],
        m.lantern,
        true,
    );

    // 6. 悬空星象弧架（铜块 + 玻璃穹顶残肋）。
    for dy in 0..=4i64 {
        let r = isqrt_i64(25 - dy * dy).max(1);
        for (sx, sz) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
            if dy >= 2 && sx < 0 {
                continue;
            }
            let mat = if (dy + sx + sz).rem_euclid(2) == 0 {
                m.copper_block
            } else {
                m.glass
            };
            out.set(Pass::Shell, [ax + sx, deck_y + 1 + dy, az + sz], mat, true);
        }
    }
}
