//! 小屋原型：废旧炭窑与冶炼营（`11×9×6`）。

use super::HutOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::HeightSource;

/// 废旧炭窑与冶炼营（`11×9×6`）：半坍塌圆弧 `cobble` 闷炭窑、雨棚工坊、石围篝火与原木垛。
pub(super) fn build_charcoal_kiln(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, ay, az] = site.anchor;
    let hm = &p.huts;
    let fill_coal = below(hash3_versioned(1, seed, 0x4B49_4C4E, ax, ay, az), 2) == 0;

    // 整平 11×9 营地基座（x in -5..=5, z in -4..=4）。
    for lz in -4i64..=4 {
        for lx in -5i64..=5 {
            let (wx, wz) = (ax + lx, az + lz);
            let surf = height.surface(seed, wx, wz).max(2);
            for y in surf.min(ay - 1)..ay {
                out.set(Pass::Foundation, [wx, y, wz], p.cobble, true);
            }
            out.set(Pass::Foundation, [wx, ay, wz], p.cobble, true);
            for ly in 1..=5 {
                out.set(Pass::Excavate, [wx, ay + ly, wz], p.air, false);
            }
        }
    }

    // 左侧半坍塌圆弧 cobble 闷炭窑（中心 [-2, ay, -1]）。
    for lz in -2i64..=2 {
        for lx in -2i64..=2 {
            let d2 = lx * lx + lz * lz;
            if (3..=5).contains(&d2) {
                let open = lz == 2 && lx == 0;
                if !open {
                    out.set(
                        Pass::Shell,
                        [ax - 2 + lx, ay + 1, az - 1 + lz],
                        p.cobble,
                        true,
                    );
                    if !(lx > 0 && lz < 0) {
                        out.set(
                            Pass::Shell,
                            [ax - 2 + lx, ay + 2, az - 1 + lz],
                            p.cobble,
                            true,
                        );
                    }
                }
            } else if d2 <= 2 {
                let blk = if fill_coal { hm.coal_block } else { hm.log };
                out.set(
                    Pass::Fixtures,
                    [ax - 2 + lx, ay + 1, az - 1 + lz],
                    blk,
                    true,
                );
            }
        }
    }

    // 右侧雨棚工坊（x in 1..=4, z in -3..=1）：workbench + furnace + casting_bed。
    for lz in [-3i64, 1] {
        for lx in [1i64, 4] {
            for ly in 1..=3 {
                out.set(Pass::Shell, [ax + lx, ay + ly, az + lz], hm.log, true);
            }
        }
    }
    for lz in -3i64..=1 {
        for lx in 1i64..=4 {
            out.set(
                Pass::Shell,
                [ax + lx, ay + 4, az + lz],
                hm.plank_slab,
                false,
            );
        }
    }
    out.set(Pass::Fixtures, [ax + 2, ay + 1, az - 2], p.workbench, true);
    out.set(Pass::Fixtures, [ax + 3, ay + 1, az - 2], p.furnace, true);
    out.set(Pass::Fixtures, [ax + 2, ay + 1, az], hm.casting_bed, true);
    out.set(Pass::Fixtures, [ax + 3, ay + 1, az], p.chest, true);

    // 前方石围篝火与原木垛。
    out.fire([ax - 1, ay + 1, az + 3], p.campfire);
    for (ox, oz) in [(-2, 3), (0, 3), (-1, 2)] {
        out.set(Pass::Shell, [ax + ox, ay + 1, az + oz], p.cobble, true);
    }
    for lx in 2i64..=4 {
        out.set(Pass::Shell, [ax + lx, ay + 1, az + 3], hm.log, false);
        if lx < 4 {
            out.set(Pass::Shell, [ax + lx, ay + 2, az + 3], hm.log, false);
        }
    }
}
