//! 气候到生态的选择：温度、湿度各量化为 0 至 4 档查 5 × 5 表，每格两个生态，
//! 由第三层“变体”噪声二选一。查询坐标带细小抖动，所以生态边界是交错的，不是直线。

pub use crate::biome::Biome;
use crate::hash::{below, hash2};
use crate::lattice::Layer;

/// 行为温度档，列为湿度档；每格是（主生态，变体生态）。
pub const BIOME_TABLE: [[(Biome, Biome); 5]; 5] = {
    use Biome::*;
    [
        [
            (SnowRidge, SnowRidge),
            (Tundra, Tundra),
            (Taiga, BirchForest),
            (Taiga, Taiga),
            (Wetland, Taiga),
        ],
        [
            (GravelFlat, GoldenWood),
            (Grove, Tundra),
            (BirchForest, Taiga),
            (Redwood, Taiga),
            (Redwood, Wetland),
        ],
        [
            (Grove, Scrub),
            (Meadow, FlowerPlain),
            (Meadow, LavenderHills),
            (Highland, Redwood),
            (Riverbank, Wetland),
        ],
        [
            (Scrub, Grove),
            (FlowerPlain, LavenderHills),
            (Highland, GoldenWood),
            (Riverbank, Meadow),
            (Rainforest, Wetland),
        ],
        [
            (RedSand, RedSand),
            (Scrub, Grove),
            (GravelFlat, FlowerPlain),
            (SteamForest, SteamForest),
            (Rainforest, SteamForest),
        ],
    ]
};

/// 查表得到该生态占用的全部（温度档，湿度档）。
pub fn tiers_of(biome: Biome) -> Vec<(usize, usize)> {
    (0..5)
        .flat_map(|t| (0..5).map(move |h| (t, h)))
        .filter(|(t, h)| {
            let (a, b) = BIOME_TABLE[*t][*h];
            a == biome || b == biome
        })
        .collect()
}

/// 气候来源：温湿度档与生态。必须是种子和坐标的纯函数。
pub trait ClimateSource: Send + Sync {
    /// 该列的（温度档，湿度档）。
    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize);
    /// 气候格点的间距。格点处的温湿度档即格点值，保底据此枚举候选。
    fn node_spacing(&self) -> i64;
    /// 该列是否取表格里的变体生态。
    fn alternate(&self, _seed: i64, _x: i64, _z: i64) -> bool {
        false
    }
    /// 该列的生态。
    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        let (t, h) = self.tiers(seed, x, z);
        let (a, b) = BIOME_TABLE[t][h];
        if a != b && self.alternate(seed, x, z) {
            b
        } else {
            a
        }
    }
}

/// 默认气候：温度、湿度、变体三层格点噪声，加两层坐标抖动。
#[derive(Clone, Debug)]
pub struct LatticeClimate {
    /// 温度。
    pub temperature: Layer,
    /// 湿度。
    pub humidity: Layer,
    /// 变体选择。
    pub variety: Layer,
    /// 边界抖动的大尺度层；逐列的细碎抖动直接取列哈希。
    pub jitter: Layer,
}

impl Default for LatticeClimate {
    fn default() -> Self {
        LatticeClimate {
            temperature: Layer::new(0x201, 384, 1000),
            humidity: Layer::new(0x202, 384, 1000),
            variety: Layer::new(0x203, 320, 1000),
            jitter: Layer::new(0x204, 32, 16),
        }
    }
}

fn tier(v: i64) -> usize {
    ((v + 1000) * 5 / 2001) as usize
}

impl LatticeClimate {
    /// 抖动后的查询坐标。
    fn warped(&self, seed: i64, x: i64, z: i64) -> (i64, i64) {
        let l = self.jitter;
        let other = Layer::new(l.purpose + 1, l.spacing, l.amp);
        let h = hash2(seed, l.purpose + 2, x, z);
        let fine = |bits: u32| below(h.rotate_left(bits), 7) as i64 - 3;
        (
            x + l.sample(seed, x, z) + fine(0),
            z + other.sample(seed, x, z) + fine(32),
        )
    }
}

impl ClimateSource for LatticeClimate {
    fn node_spacing(&self) -> i64 {
        self.temperature.spacing
    }

    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
        let (x, z) = self.warped(seed, x, z);
        (
            tier(self.temperature.sample(seed, x, z)),
            tier(self.humidity.sample(seed, x, z)),
        )
    }

    fn alternate(&self, seed: i64, x: i64, z: i64) -> bool {
        let (x, z) = self.warped(seed, x, z);
        self.variety.sample(seed, x, z) > 0
    }

    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        // 抖动只算一次。
        let (x, z) = self.warped(seed, x, z);
        let t = tier(self.temperature.sample(seed, x, z));
        let h = tier(self.humidity.sample(seed, x, z));
        let (a, b) = BIOME_TABLE[t][h];
        if a != b && self.variety.sample(seed, x, z) > 0 {
            b
        } else {
            a
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_occupies_a_cell_and_surfaces_differ() {
        for b in Biome::ALL {
            assert!(!tiers_of(b).is_empty(), "{b:?} 不在表里");
        }
        let mut reg = mw_world::Registry::new();
        let p = crate::palette::Palette::register(&mut reg).unwrap();
        let tops: std::collections::BTreeSet<_> =
            Biome::ALL.iter().map(|b| b.ground(&p).0).collect();
        // 只有温润草原和蒸林共用草方块，靠树种和植物区分。
        assert_eq!(tops.len(), Biome::ALL.len() - 1);
    }

    #[test]
    fn tier_bounds() {
        assert_eq!(tier(-1000), 0);
        assert_eq!(tier(1000), 4);
        assert_eq!(tier(0), 2);
    }

    #[test]
    fn habitable_biomes_cover_most_of_the_land() {
        let c = LatticeClimate::default();
        let mut seen = std::collections::BTreeSet::new();
        let (mut good, mut all) = (0, 0);
        for seed in [1, 5, 2026] {
            for i in 0..120 {
                for j in 0..120 {
                    let b = c.biome(seed, i * 97 - 5800, j * 89 - 5300);
                    seen.insert(b);
                    good += i32::from(b.habitable());
                    all += 1;
                }
            }
        }
        assert!(seen.len() >= 16, "{seen:?}");
        assert!(good * 3 >= all * 2, "宜居只占 {good}/{all}");
    }
}
