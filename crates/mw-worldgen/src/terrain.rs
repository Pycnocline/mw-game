//! 高度来源：多层整数噪声叠加，山体遮罩和河流切入。

use crate::lattice::{sum_layers, Layer};

pub const SEA_LEVEL: i64 = 62;

/// 返回地表最高实心方块的 y。实现必须是只依赖种子和坐标的纯函数。
pub trait HeightSource: Send + Sync {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64;
}

#[derive(Clone, Debug)]
pub struct LayeredTerrain {
    pub base: i64,
    pub hills: Vec<Layer>,
    pub mountain: Layer,
    pub river: Layer,
    /// 台地遮罩：取值高于阈值处，基础高度按台阶取整，形成大片平地。
    pub terrace: Layer,
    pub terrace_step: i64,
}

impl Default for LayeredTerrain {
    fn default() -> Self {
        LayeredTerrain {
            base: 66,
            hills: vec![
                Layer::new(0x101, 256, 26),
                Layer::new(0x102, 64, 9),
                Layer::new(0x103, 16, 3),
            ],
            mountain: Layer::new(0x110, 192, 60),
            river: Layer::new(0x120, 128, 32),
            terrace: Layer::new(0x130, 160, 20),
            terrace_step: 6,
        }
    }
}

/// 台地里丘陵起伏保留的百分比。
const TERRACE_RELIEF: i64 = 45;

/// 河道影响的宽度：`river` 层取值离零这么远以内才向下切，边缘处影响为零。
const RIVER_REACH: i64 = 22;

impl LayeredTerrain {
    /// 台地：把高度压成一级一级的平台。每级前 60% 是平的，其余是一段斜坡，
    /// 所以台阶之间是缓坡而不是垂直的墙。
    fn terraced(&self, h: i64) -> i64 {
        let step = self.terrace_step;
        let (q, t) = (h.div_euclid(step), h.rem_euclid(step));
        let flat = step * 6 / 10;
        let rise = if t > flat {
            (t - flat) * step / (step - flat)
        } else {
            0
        };
        q * step + rise
    }
}

/// 把 `from` 往 `to` 拉，`weight` 取 0 到 1024。
fn mix(from: i64, to: i64, weight: i64) -> i64 {
    from + (to - from) * weight / 1024
}

impl HeightSource for LayeredTerrain {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        let hills = sum_layers(&self.hills, seed, x, z);
        // 台地遮罩从 -10 到 0 渐变：台地里丘陵起伏减半，再压成平台，台地与丘陵之间没有断崖。
        let mask = self.terrace.sample(seed, x, z);
        let w = if mask > -10 {
            (mask + 10).min(10) * 1024 / 10
        } else {
            0
        };
        let mut h = self.base + mix(hills, hills * TERRACE_RELIEF / 100, w);
        if w > 0 {
            h = mix(h, self.terraced(h), w);
        }
        let peak = self.mountain.sample(seed, x, z) - 24;
        if peak > 0 {
            h += peak * 3 / 2;
        }
        // 河道：离河心越近影响越强（二次渐变），河床随 |r| 缓缓抬高成岸坡。
        let d = self.river.sample(seed, x, z).abs();
        if d < RIVER_REACH {
            let s = (RIVER_REACH - d) * 1024 / RIVER_REACH;
            // 河床带一点细小起伏，浅滩和沙洲不会是一整片平地。
            let ripple = self.hills[1..]
                .iter()
                .map(|l| l.sample(seed, x, z))
                .sum::<i64>()
                / 2;
            let bed = SEA_LEVEL - 3 + d + ripple;
            if bed < h {
                h = mix(h, bed, s * s / 1024);
            }
        }
        h.clamp(4, 230)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_bounded() {
        let t = LayeredTerrain::default();
        for x in (-400..400).step_by(37) {
            for z in (-400..400).step_by(41) {
                let h = t.surface(11, x, z);
                assert_eq!(h, t.surface(11, x, z));
                assert!((4..=230).contains(&h));
            }
        }
    }

    /// 相邻两列的高度差：没有垂直的断崖。台地和河道的边界是渐变的。
    #[test]
    fn neighbouring_columns_never_form_tall_cliffs() {
        let t = LayeredTerrain::default();
        for seed in [1, 2026] {
            let (mut steep, mut total) = (0u32, 0u32);
            for x in (-900..900).step_by(2) {
                for z in (-900..900).step_by(3) {
                    let h = t.surface(seed, x, z);
                    let d = (t.surface(seed, x + 1, z) - h)
                        .abs()
                        .max((t.surface(seed, x, z + 1) - h).abs());
                    assert!(d <= 10, "seed {seed} ({x},{z}) 落差 {d}");
                    total += 1;
                    steep += u32::from(d >= 5);
                }
            }
            // 以前约 5% 的列有五格以上的断崖。
            assert!(steep * 200 < total, "seed {seed}: {steep}/{total}");
        }
    }

    #[test]
    fn terrace_risers_are_ramps_and_flats_stay_flat() {
        let t = LayeredTerrain::default();
        let out: Vec<i64> = (0..60).map(|h| t.terraced(h)).collect();
        assert!(
            out.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] <= 3),
            "{out:?}"
        );
        assert_eq!(out[6], 6);
        assert_eq!(out[7], out[8], "每级前一段是平的");
    }

    #[test]
    fn varied_terrain_with_water_and_land() {
        let t = LayeredTerrain::default();
        let hs: Vec<i64> = (0..80)
            .flat_map(|i| (0..80).map(move |j| (i * 25 - 1000, j * 25 - 1000)))
            .map(|(x, z)| t.surface(3, x, z))
            .collect();
        assert!(hs.iter().any(|h| *h < SEA_LEVEL));
        assert!(hs.iter().any(|h| *h > SEA_LEVEL + 20));
        assert!(*hs.iter().max().unwrap() - *hs.iter().min().unwrap() > 40);
    }
}
