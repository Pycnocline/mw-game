//! 第二组四处布景。机位所经过的中轴通道和后方横移走廊保持畅通。
use super::{Scene, Sequence, GROUND};

impl Sequence {
    pub(super) fn alternate(&self, x: i32, z: i32, put: &mut impl FnMut(i32, &str)) {
        let side = x.abs();
        let row = z + self.variant();
        let h = GROUND;
        let n = self.noise(x, z);
        match self.scene {
            // 午后的林间花圃，树冠跨过走道，移动生物在低矮绿篱之间穿行。
            Scene::Meadow => {
                put(h - 1, "base:grass");
                if side < 4 || z > 4 {
                    return;
                }
                let distance = ((side - 4) % 6 - 2).abs() + (row.rem_euclid(6) - 2).abs();
                if distance == 0 {
                    for y in h..h + 4 {
                        put(y, "base:log");
                    }
                } else if side == 4 && row.rem_euclid(5) != 0 {
                    put(h, "base:leaves");
                } else if n.is_multiple_of(3) {
                    put(h, "base:flower_red");
                }
                if distance <= 3 {
                    for y in h + 4..=h + 7 - distance {
                        put(y, "base:leaves");
                    }
                }
            }
            // 傍晚的雨港，码头两侧的木桩和对岸窗灯倒映在水中。
            Scene::Rain => {
                if z <= 3 && z > -11 && side < 14 {
                    put(h - 2, "base:stone");
                    put(h - 1, "base:water");
                    if side == 4 && row.rem_euclid(3) == 0 {
                        put(h, "base:log");
                        put(h + 1, "base:industrial_lamp");
                    }
                } else if z == -11 {
                    for y in h - 1..=h + 4 {
                        let lit = (h + 1..=h + 2).contains(&y) && x.rem_euclid(4) == 0;
                        put(
                            y,
                            if lit {
                                "base:industrial_lamp"
                            } else {
                                "base:brick"
                            },
                        );
                    }
                } else {
                    put(h - 1, "base:planks");
                }
            }
            // 有天窗的装配厅，两侧高低交替的机器塔由横梁连接。
            Scene::Workshop => {
                if side > 10 || z.abs() > 14 {
                    return;
                }
                put(h - 1, "base:brick");
                if side == 10 || z.abs() == 14 {
                    for y in h..h + 8 {
                        put(y, "base:planks");
                    }
                } else if z <= 4 && side >= 3 && side % 3 == 0 {
                    for y in h..h + 2 + (n % 4) as i32 {
                        let kind = if (y + x + z) % 2 == 0 {
                            "base:air_separator_t2"
                        } else {
                            "base:bulk_furnace_t1"
                        };
                        put(y, kind);
                    }
                }
                if row.rem_euclid(4) == 0 {
                    put(h + 6, "base:log");
                    if side == 2 {
                        put(h + 5, "base:industrial_lamp");
                    }
                }
                put(h + 8, if side < 3 { "base:glass" } else { "base:brick" });
            }
            // 黎明前的水上回廊。快速转头时，近处门柱依次遮挡远处灯阵。
            Scene::Turn => {
                let deck = side <= 2 || z >= 5;
                put(h - 1, if deck { "base:planks" } else { "base:water" });
                if z < 5 && row.rem_euclid(5) == 0 {
                    if side == 3 {
                        for y in h..h + 5 {
                            put(y, "base:brick");
                        }
                    }
                    if side <= 4 {
                        put(h + 5, "base:log");
                    }
                    if matches!(side, 2 | 10 | 15) {
                        put(h + 4, "base:industrial_lamp");
                    }
                }
            }
        }
    }
}
