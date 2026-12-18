//! 气候查表（biome-catalog.md 第 1 节）：温度、湿度各量化为 0 至 4 档，查 5 × 5 表得地貌带。

use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};

/// 十一个地貌带（`docs/design/world/content-proposals.md` 第 4 节）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Biome {
    /// 冻原：霜苔。
    Tundra,
    /// 针叶林。
    Taiga,
    /// 干草原。
    Scrub,
    /// 温润草原。
    Meadow,
    /// 高地：混交的阔叶林，白桦与橡树。
    Highland,
    /// 河岸。
    Riverbank,
    /// 湿地。
    Wetland,
    /// 赤砂带：赤晶。
    RedSand,
    /// 蒸林带：胶汁藤。
    SteamForest,
    /// 雪脊。
    SnowRidge,
    /// 砾滩。
    GravelFlat,
}

/// 行为温度档，列为湿度档。
pub const BIOME_TABLE: [[Biome; 5]; 5] = {
    use Biome::*;
    [
        [SnowRidge, SnowRidge, Taiga, Taiga, Wetland],
        [GravelFlat, Tundra, Taiga, Taiga, Wetland],
        [Scrub, Highland, Meadow, Riverbank, Wetland],
        [Scrub, Scrub, Highland, Riverbank, Wetland],
        [RedSand, Scrub, GravelFlat, SteamForest, Wetland],
    ]
};

impl Biome {
    /// 地表与填充方块。
    pub fn ground(self, p: &Palette) -> (BlockId, BlockId) {
        use crate::land::Surface as S;
        let l = |s: S| p.land.surface(s);
        let loam = p.land.topsoil_loam;
        match self {
            Biome::RedSand => (p.red_sand, p.red_sand),
            Biome::Tundra => (p.snow, p.dirt),
            Biome::Scrub => (l(S::DrySteppe), p.gravel),
            Biome::Meadow => (p.grass, loam),
            Biome::SteamForest => (p.grass, loam),
            Biome::Taiga => (l(S::Boreal), p.dirt),
            Biome::Highland => (l(S::Highland), p.dirt),
            Biome::Riverbank => (l(S::Riverbank), p.dirt),
            Biome::Wetland => (l(S::Wetland), p.dirt),
            Biome::SnowRidge => (l(S::SnowRidge), p.dirt),
            Biome::GravelFlat => (l(S::GravelFlat), p.gravel),
        }
    }

    /// 每千个地表列中的树木起点数。
    pub fn tree_permille(self) -> u64 {
        match self {
            Biome::Tundra => 2,
            Biome::Taiga => 60,
            Biome::Scrub => 5,
            Biome::Meadow => 8,
            Biome::Highland => 90,
            Biome::Riverbank => 25,
            Biome::Wetland => 40,
            Biome::RedSand => 0,
            Biome::SteamForest => 130,
            Biome::SnowRidge => 1,
            Biome::GravelFlat => 3,
        }
    }
}

/// 查表得到该地貌带的全部（温度档，湿度档）。
pub fn tiers_of(biome: Biome) -> Vec<(usize, usize)> {
    (0..5)
        .flat_map(|t| (0..5).map(move |h| (t, h)))
        .filter(|(t, h)| BIOME_TABLE[*t][*h] == biome)
        .collect()
}

pub trait ClimateSource: Send + Sync {
    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize);
    /// 气候格点的间距。格点处的温湿度档即格点值，保底据此枚举候选。
    fn node_spacing(&self) -> i64;
    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        let (t, h) = self.tiers(seed, x, z);
        BIOME_TABLE[t][h]
    }
}

#[derive(Clone, Debug)]
pub struct LatticeClimate {
    pub temperature: Layer,
    pub humidity: Layer,
}

impl Default for LatticeClimate {
    fn default() -> Self {
        LatticeClimate {
            temperature: Layer::new(0x201, 384, 1000),
            humidity: Layer::new(0x202, 384, 1000),
        }
    }
}

fn tier(v: i64) -> usize {
    ((v + 1000) * 5 / 2001) as usize
}

impl ClimateSource for LatticeClimate {
    fn node_spacing(&self) -> i64 {
        self.temperature.spacing
    }

    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
        (
            tier(self.temperature.sample(seed, x, z)),
            tier(self.humidity.sample(seed, x, z)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_design_examples() {
        assert_eq!(BIOME_TABLE[4][3], Biome::SteamForest);
        assert_eq!(BIOME_TABLE[2][2], Biome::Meadow);
        assert_eq!(BIOME_TABLE[1][1], Biome::Tundra);
        assert_eq!(BIOME_TABLE[4][0], Biome::RedSand);
    }

    /// 提议的 5 × 5 表：十一个地貌带各至少占一格，已定的四格不变。
    #[test]
    fn every_biome_occupies_a_cell_and_surfaces_differ() {
        let all = [
            Biome::Tundra,
            Biome::Taiga,
            Biome::Scrub,
            Biome::Meadow,
            Biome::Highland,
            Biome::Riverbank,
            Biome::Wetland,
            Biome::RedSand,
            Biome::SteamForest,
            Biome::SnowRidge,
            Biome::GravelFlat,
        ];
        for b in all {
            assert!(!tiers_of(b).is_empty(), "{b:?} 不在表里");
        }
        let mut reg = mw_world::Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let tops: std::collections::BTreeSet<_> = all.iter().map(|b| b.ground(&p).0).collect();
        // 只有温润草原和蒸林带共用草方块，靠沃壤填充层、树种和植物区分。
        assert_eq!(tops.len(), all.len() - 1);
    }

    #[test]
    fn tier_bounds() {
        assert_eq!(tier(-1000), 0);
        assert_eq!(tier(1000), 4);
        assert_eq!(tier(0), 2);
    }

    #[test]
    fn many_biomes_appear() {
        let c = LatticeClimate::default();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..100 {
            for j in 0..100 {
                seen.insert(c.biome(5, i * 97 - 5000, j * 89 - 5000));
            }
        }
        assert!(seen.len() >= 9, "{seen:?}");
    }
}
