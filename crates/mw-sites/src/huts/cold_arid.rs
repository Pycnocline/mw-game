//! 小屋原型组 B：冻原半地穴穹顶窖屋、赤砂风塔蓄水舍。

use super::HutOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 冻原半地穴穹顶窖屋（`9×9×7`）：低矮 `snow` + `stone_slab` 穹顶、可通行 `L` 型冷阱隧道与中央 `campfire`。
pub(super) fn build_tundra_cellar(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, ay, az] = site.anchor;
    let hm = &p.huts;
    let floor_y = (ay - 3).max(4);

    // 主体 9×9 半地穴（x in -4..=4, z in -4..=4）。
    for lz in -4i64..=4 {
        for lx in -4i64..=4 {
            let (wx, wz) = (ax + lx, az + lz);
            let wall = lx.abs() == 4 || lz.abs() == 4;
            out.set(Pass::Foundation, [wx, floor_y, wz], p.cobble, true);
            for ly in 1..=3 {
                if wall {
                    let blk = if ly == 1 { hm.permafrost } else { p.cobble };
                    out.set(Pass::Shell, [wx, floor_y + ly, wz], blk, true);
                } else {
                    out.set(Pass::Excavate, [wx, floor_y + ly, wz], p.air, true);
                }
            }
        }
    }

    // 低矮雪顶与石板穹顶 + 中央排烟口。
    for lz in -4i64..=4 {
        for lx in -4i64..=4 {
            let d2 = lx * lx + lz * lz;
            if d2 <= 25 {
                let top_y = if d2 <= 4 { floor_y + 5 } else { floor_y + 4 };
                if lx == 0 && lz == 0 {
                    out.set(Pass::Excavate, [ax, top_y, az], p.air, true);
                    out.set(Pass::Excavate, [ax, top_y + 1, az], p.air, true);
                    out.set(Pass::Shell, [ax, top_y + 1, az + 1], p.cobble, true);
                } else {
                    let roof_blk = if d2 <= 13 { hm.stone_slab } else { hm.snow };
                    out.set(Pass::Shell, [ax + lx, top_y, az + lz], roof_blk, true);
                    if d2 <= 13 && (lx + lz).rem_euclid(2) == 0 {
                        out.set(
                            Pass::Weathering,
                            [ax + lx, top_y + 1, az + lz],
                            p.snow_layer,
                            false,
                        );
                    }
                }
            }
        }
    }

    // 可通行 L 型防风雪冷阱隧道（内高 2 格空气，配 wooden_door）。
    // 南向段：(0, z = 4..=6) -> 东转段：(x = 0..=2, z = 6)。
    for lz in 3i64..=6 {
        let wy = floor_y;
        out.set(Pass::Foundation, [ax, wy, az + lz], p.cobble, true);
        out.set(Pass::Excavate, [ax, wy + 1, az + lz], p.air, true);
        out.set(Pass::Excavate, [ax, wy + 2, az + lz], p.air, true);
        out.set(Pass::Shell, [ax - 1, wy + 1, az + lz], hm.permafrost, true);
        if lz != 6 {
            out.set(Pass::Shell, [ax + 1, wy + 1, az + lz], hm.permafrost, true);
        }
        out.set(Pass::Shell, [ax, wy + 3, az + lz], hm.stone_slab, true);
    }
    for lx in 0i64..=2 {
        out.set(Pass::Foundation, [ax + lx, floor_y, az + 6], p.cobble, true);
        out.set(Pass::Excavate, [ax + lx, floor_y + 1, az + 6], p.air, true);
        out.set(Pass::Excavate, [ax + lx, floor_y + 2, az + 6], p.air, true);
        out.set(
            Pass::Shell,
            [ax + lx, floor_y + 3, az + 6],
            hm.stone_slab,
            true,
        );
    }
    // 隧道出口阶梯接回地表。
    let exit_surf = height.surface(seed, ax + 3, az + 6).max(floor_y);
    for y in floor_y..exit_surf {
        out.set(Pass::Foundation, [ax + 3, y, az + 6], p.cobble, true);
        out.set(Pass::Excavate, [ax + 3, y + 1, az + 6], p.air, true);
        out.set(Pass::Excavate, [ax + 3, y + 2, az + 6], p.air, true);
    }
    // 木门设置在隧道与主室交界。
    out.set(
        Pass::Fixtures,
        [ax, floor_y + 1, az + 4],
        hm.door_lower,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax, floor_y + 2, az + 4],
        hm.door_upper,
        true,
    );

    // 中央暖色篝火、储粮箱与霜苔点缀。
    out.fire([ax, floor_y + 1, az], p.campfire);
    out.set(Pass::Fixtures, [ax - 2, floor_y + 1, az - 2], p.chest, true);
    out.set(
        Pass::Fixtures,
        [ax + 2, floor_y + 1, az - 2],
        hm.stool,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 3, floor_y + 1, az - 3],
        hm.frost_moss,
        true,
    );
}

/// 赤砂风塔蓄水舍（`9×9×12`）：平顶厚墙砂岩屋、高出屋顶 5 格的开口捕风烟囱与地下蓄水小池。
pub(super) fn build_windcatcher_cistern(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    p: &BlockPalette,
    out: &mut HutOutput,
) {
    let [ax, ay, az] = site.anchor;
    let hm = &p.huts;
    let roof_y = ay + 5;

    // 地下蓄水小池（x in -2..=2, z in -2..=2, y = ay - 3..=ay - 2）。
    for lz in -2i64..=2 {
        for lx in -2i64..=2 {
            let rim = lx.abs() == 2 || lz.abs() == 2;
            out.set(
                Pass::Foundation,
                [ax + lx, ay - 4, az + lz],
                hm.sandstone,
                true,
            );
            if rim {
                out.set(
                    Pass::Foundation,
                    [ax + lx, ay - 3, az + lz],
                    hm.sandstone,
                    true,
                );
                out.set(
                    Pass::Foundation,
                    [ax + lx, ay - 2, az + lz],
                    hm.sandstone,
                    true,
                );
            } else {
                out.set(Pass::Foundation, [ax + lx, ay - 3, az + lz], hm.water, true);
                out.set(Pass::Foundation, [ax + lx, ay - 2, az + lz], hm.water, true);
                out.set(Pass::Excavate, [ax + lx, ay - 1, az + lz], p.air, true);
            }
        }
    }

    // 主体 9×9 平顶厚墙砂岩屋（x in -4..=4, z in -4..=4）。
    for lz in -4i64..=4 {
        for lx in -4i64..=4 {
            let (wx, wz) = (ax + lx, az + lz);
            let surf = height.surface(seed, wx, wz).max(2);
            for y in surf.min(ay - 1)..ay {
                if lx.abs() > 1 || lz.abs() > 1 {
                    out.set(Pass::Foundation, [wx, y, wz], hm.sandstone, true);
                }
            }
            if lx.abs() > 1 || lz.abs() > 1 {
                out.set(Pass::Foundation, [wx, ay, wz], hm.sandstone, true);
            }
            for ly in 1..=4 {
                let wall = lx.abs() == 4 || lz.abs() == 4;
                if wall {
                    let door = lz == 4 && lx == 0 && ly <= 2;
                    let win = lx.abs() == 4 && lz == 0 && ly == 2;
                    let blk = if door {
                        p.air
                    } else if win {
                        p.glass
                    } else if ly == 4 {
                        hm.red_sand
                    } else {
                        hm.sandstone
                    };
                    out.set(Pass::Shell, [wx, ay + ly, wz], blk, door);
                } else {
                    out.set(Pass::Excavate, [wx, ay + ly, wz], p.air, false);
                }
            }
            if lx != 0 || lz != 0 {
                out.set(Pass::Shell, [wx, roof_y, wz], hm.sandstone, false);
            }
        }
    }

    // 开口捕风烟囱：高出屋顶 5 格（y = roof_y + 1..=roof_y + 5），竖井直通地下蓄水池。
    for y in (ay - 1)..=(roof_y + 5) {
        for lz in -1i64..=1 {
            for lx in -1i64..=1 {
                let shell = lx.abs() == 1 || lz.abs() == 1;
                if shell {
                    let vent = y == roof_y + 5 && (lx == 0 || lz == 0);
                    out.set(
                        Pass::Shell,
                        [ax + lx, y, az + lz],
                        if vent { p.air } else { hm.sandstone },
                        true,
                    );
                } else {
                    out.set(Pass::Shell, [ax + lx, y, az + lz], p.air, true);
                }
            }
        }
    }
    // 门前遮阳帘与设施。
    for lx in -1i64..=1 {
        let cloth = if lx == 0 {
            hm.cloth_white
        } else {
            hm.cloth_orange
        };
        out.set(Pass::Fixtures, [ax + lx, ay + 3, az + 5], cloth, true);
    }
    out.set(Pass::Fixtures, [ax - 2, ay + 1, az + 2], p.furnace, true);
    out.set(Pass::Fixtures, [ax + 2, ay + 1, az + 2], p.chest, true);
    out.fire([ax, ay + 3, az + 4], hm.lantern_hanging);
}
