//! 小屋原型组 A：河湾高脚渔寮、悬崖采石斜棚。

use super::HutOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 河湾高脚渔寮（`9×11×9`）：桩基入 `silt`、悬空栈台、晾网栏、斜坡顶与栈脚沉箱。
pub(super) fn build_stilt_fishery(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, _, az] = site.anchor;
    let deck_y = (SEA_LEVEL + 3).clamp(16, 210);
    let hm = &p.huts;
    let log = p.theme(site.metrics.dominant_biome).pillar;

    // 4 角 + 边中木桩，全部直达河床/地表并在河底垫入淤泥。
    for lz in [-5i64, -2, 2, 5] {
        for lx in [-4i64, 0, 4] {
            if lz.abs() == 2 && lx == 0 {
                continue;
            }
            let (wx, wz) = (ax + lx, az + lz);
            let surf = height.surface(seed, wx, wz).max(2);
            let bottom = if surf <= SEA_LEVEL { surf - 1 } else { surf }.max(1);
            if surf <= SEA_LEVEL {
                out.set(Pass::Foundation, [wx, bottom, wz], hm.silt, true);
                for y in (bottom + 1)..deck_y {
                    out.set(Pass::Foundation, [wx, y, wz], log, true);
                }
            } else {
                for y in bottom..deck_y {
                    out.set(Pass::Foundation, [wx, y, wz], log, true);
                }
            }
        }
    }

    // 悬空栈台（9×11：x in -4..=4, z in -5..=5）。
    for lz in -5i64..=5 {
        for lx in -4i64..=4 {
            out.set(Pass::Foundation, [ax + lx, deck_y, az + lz], p.planks, true);
            // 清除栈台上 1..=6 格空腔。
            for ly in 1..=6 {
                out.set(
                    Pass::Excavate,
                    [ax + lx, deck_y + ly, az + lz],
                    p.air,
                    false,
                );
            }
        }
    }

    // 后段木屋（x in -3..=3, z in -4..=1, y = deck_y+1..=deck_y+4）。
    for ly in 1..=4 {
        for lz in -4i64..=1 {
            for lx in -3i64..=3 {
                let edge = lx == -3 || lx == 3 || lz == -4 || lz == 1;
                if !edge {
                    continue;
                }
                let is_door = lz == 1 && lx == 0 && ly <= 2;
                let is_win = (lx == -3 || lx == 3) && lz == -1 && ly == 2;
                let blk = if is_door {
                    p.air
                } else if is_win {
                    p.glass
                } else if lx.abs() == 3 && (lz == -4 || lz == 1) {
                    log
                } else {
                    p.planks
                };
                out.set(Pass::Shell, [ax + lx, deck_y + ly, az + lz], blk, is_door);
            }
        }
    }
    // 斜坡屋顶（沿 X 收分）+ 门前檐灯。
    for s in 0..=4i64 {
        let rx = 4 - s;
        if rx < 0 {
            break;
        }
        for lz in -4i64..=2 {
            out.set(
                Pass::Shell,
                [ax - rx, deck_y + 4 + s, az + lz],
                hm.plank_slab,
                false,
            );
            out.set(
                Pass::Shell,
                [ax + rx, deck_y + 4 + s, az + lz],
                hm.plank_slab,
                false,
            );
        }
    }
    // 前栈台晾网木栏与设施。
    for lx in -4i64..=4 {
        if lx.abs() >= 2 {
            out.set(Pass::Fixtures, [ax + lx, deck_y + 1, az + 5], p.fence, true);
        }
    }
    out.set(
        Pass::Fixtures,
        [ax, deck_y + 3, az + 2],
        hm.lantern_hanging,
        true,
    );
    out.set(Pass::Fixtures, [ax - 2, deck_y + 1, az - 2], hm.table, true);
    out.set(Pass::Fixtures, [ax + 2, deck_y + 1, az - 2], p.chest, true);
    out.set(Pass::Fixtures, [ax + 2, deck_y + 1, az + 3], hm.stool, true);
    out.fire([ax - 2, deck_y + 1, az + 3], p.campfire);

    // 低概率栈脚沉箱（clay / copper_ingot，确定性哈希）。
    let h = hash3_versioned(1, seed, 0x4653_4831, ax, deck_y, az);
    if below(h, 4) == 0 {
        let bed = height.surface(seed, ax + 4, az + 4).max(2);
        out.set(Pass::Fixtures, [ax + 4, bed + 1, az + 4], p.chest, true);
    }
}

/// 悬崖采石斜棚（`8×6×7`）：挡土坎、单坡 `plank_stairs` 斜棚、废料堆与浅矿洞（必含铜/铁/煤）。
pub(super) fn build_quarry_leanto(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, ay, az] = site.anchor;
    let hm = &p.huts;
    let (x0, x1, z0, z1) = (-4i64, 3i64, -3i64, 2i64);

    // 地面整平 + 下探支撑至真实地表，保证缓坡也绝不浮空。
    for lz in z0..=z1 {
        for lx in x0..=x1 {
            let (wx, wz) = (ax + lx, az + lz);
            let surf = height.surface(seed, wx, wz).max(2);
            for y in surf.min(ay - 1)..ay {
                out.set(Pass::Foundation, [wx, y, wz], p.cobble, true);
            }
            out.set(Pass::Foundation, [wx, ay, wz], p.cobble, true);
            for ly in 1..=6 {
                out.set(Pass::Excavate, [wx, ay + ly, wz], p.air, false);
            }
        }
    }

    // 背侧石质挡土坎（即便坡度不足也自筑稳固岩壁）。
    for lx in x0..=x1 {
        for ly in 1..=5 {
            let blk = if ly == 5 { p.stone } else { p.cobble };
            out.set(Pass::Shell, [ax + lx, ay + ly, az + z0], blk, true);
        }
    }
    // 两侧半矮围墙与前排原木撑杆。
    for lz in (z0 + 1)..=z1 {
        for ly in 1..=3 {
            out.set(Pass::Shell, [ax + x0, ay + ly, az + lz], p.cobble, false);
        }
    }
    for lx in [x0, x1] {
        for ly in 1..=3 {
            out.set(Pass::Shell, [ax + lx, ay + ly, az + z1], hm.log, true);
        }
    }
    // 单坡 plank_stairs 斜棚。
    for (i, lz) in (z0..=z1).enumerate() {
        let ry = ay + 5 - (i as i64 / 2);
        for lx in x0..=x1 {
            out.set(Pass::Shell, [ax + lx, ry, az + lz], hm.plank_stairs, false);
        }
    }

    // 地面 cobble/gravel 废料堆。
    out.set(Pass::Shell, [ax + 2, ay + 1, az + 2], p.env.gravel, false);
    out.set(Pass::Shell, [ax + 3, ay + 1, az + 2], p.cobble, false);
    out.set(Pass::Shell, [ax + 3, ay + 1, az + 1], p.env.gravel, false);

    // 浅矿洞（深 7 格斜向入口），底部必露铜/铁/煤之一。
    let ore = match below(hash3_versioned(1, seed, 0x5152_5931, ax, ay, az), 3) {
        0 => hm.ore_copper,
        1 => hm.ore_iron,
        _ => hm.ore_coal,
    };
    for step in 0..7i64 {
        let dy = ay - step;
        let dz = az - 1 - (step / 2);
        for hx in -1..=0i64 {
            out.set(Pass::Excavate, [ax + hx, dy, dz], p.air, true);
            out.set(Pass::Excavate, [ax + hx, dy + 1, dz], p.air, true);
            out.set(Pass::Shell, [ax + hx, dy - 1, dz], p.stone, true);
        }
    }
    // 矿洞尽头矿脉（保证玩家挖采可见）。
    out.set(Pass::Fixtures, [ax - 1, ay - 6, az - 4], ore, true);
    out.set(Pass::Fixtures, [ax, ay - 6, az - 4], ore, true);
    out.set(Pass::Fixtures, [ax - 1, ay - 5, az - 4], ore, true);

    // 工位与照明。
    out.set(Pass::Fixtures, [ax - 2, ay + 1, az - 1], p.workbench, true);
    out.set(Pass::Fixtures, [ax - 2, ay + 1, az], p.furnace, true);
    out.set(Pass::Fixtures, [ax + 2, ay + 1, az - 1], p.chest, true);
    out.fire([ax + 1, ay + 1, az + 1], p.torch);
}
