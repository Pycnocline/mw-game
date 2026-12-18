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

impl HeightSource for LayeredTerrain {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        let mut h = self.base + sum_layers(&self.hills, seed, x, z);
        if self.terrace.sample(seed, x, z) > -10 {
            h = h.div_euclid(self.terrace_step) * self.terrace_step + 2;
        }
        let peak = self.mountain.sample(seed, x, z) - 24;
        if peak > 0 {
            h += peak * 3 / 2;
        }
        // 河道：river 层取值接近 0 的地方向下切，坡度由 |r| 决定。
        let d = self.river.sample(seed, x, z).abs();
        if d < 8 {
            h = h.min(SEA_LEVEL - 3 + d * 2);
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
