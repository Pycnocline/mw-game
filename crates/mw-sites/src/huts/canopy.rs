//! 小屋原型：巨冠林间哨棚（`7×7×16`）。

use super::HutOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 巨冠林间哨棚（`7×7×16`）：粗木主干悬空方台、`ladder_wood`（断一截）+ `hatch_wood`、布帘遮篷。
pub(super) fn build_canopy_watch(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, ay, az] = site.anchor;
    let hm = &p.huts;
    let log = p.theme(site.metrics.dominant_biome).pillar;
    let plat_y = (ay + 10).min(238);
    let base_y = height.surface(seed, ax, az).max(2).min(ay);

    // 2×2 粗木主干一直扎根地表。
    for lz in 0..=1i64 {
        for lx in 0..=1i64 {
            let s = height.surface(seed, ax + lx, az + lz).max(2).min(base_y);
            for y in s..=plat_y {
                out.set(Pass::Foundation, [ax + lx, y, az + lz], log, true);
            }
        }
    }
    // 悬空方台（7×7：-3..=3）。
    for lz in -3i64..=3 {
        for lx in -3i64..=3 {
            let is_hatch = lx == -1 && lz == 0;
            let blk = if is_hatch { hm.hatch } else { p.planks };
            out.set(Pass::Foundation, [ax + lx, plat_y, az + lz], blk, true);
            for ly in 1..=5 {
                out.set(
                    Pass::Excavate,
                    [ax + lx, plat_y + ly, az + lz],
                    p.air,
                    false,
                );
            }
        }
    }
    // 梯子（故意断一截 y = base_y + 3，鼓励玩家修补攀爬）。
    let gap_y = base_y + 3;
    for y in (base_y + 1)..plat_y {
        if y == gap_y {
            out.set(Pass::Excavate, [ax - 1, y, az], p.air, true);
        } else {
            out.set(Pass::Fixtures, [ax - 1, y, az], hm.ladder, true);
        }
    }
    // 四角矮栏 + 柱子 + 布帘遮篷。
    for lz in -3i64..=3 {
        for lx in -3i64..=3 {
            let edge = lx.abs() == 3 || lz.abs() == 3;
            let corner = lx.abs() == 3 && lz.abs() == 3;
            if corner {
                for ly in 1..=3 {
                    out.set(Pass::Shell, [ax + lx, plat_y + ly, az + lz], log, true);
                }
            } else if edge {
                out.set(
                    Pass::Fixtures,
                    [ax + lx, plat_y + 1, az + lz],
                    p.fence,
                    true,
                );
                if lz == -3 || lz == 3 {
                    out.set(
                        Pass::Fixtures,
                        [ax + lx, plat_y + 3, az + lz],
                        hm.curtain,
                        true,
                    );
                }
            }
        }
    }
    // 平台顶篷与设施。
    for lz in -3i64..=3 {
        for lx in -3i64..=3 {
            out.set(
                Pass::Shell,
                [ax + lx, plat_y + 4, az + lz],
                hm.plank_slab,
                false,
            );
        }
    }
    out.set(
        Pass::Fixtures,
        [ax, plat_y + 3, az],
        hm.lantern_hanging,
        true,
    );
    out.set(Pass::Fixtures, [ax + 2, plat_y + 1, az - 2], hm.stool, true);
    out.set(Pass::Fixtures, [ax - 2, plat_y + 1, az + 2], p.chest, true);
}
