//! 生态（地貌带）清单与各生态的静态属性：中文名、宜居与否、地表、树木密度、起伏。
//!
//! 气候到生态的选择在 [`crate::climate`]，花草表在装饰阶段，树形在 [`crate::tree_shapes`]。

use crate::land::Surface as S;
use crate::palette::{BlockId, Palette};

/// 生态。前十一种见 `docs/design/world/content-proposals.md` 第 4 节，其余为宜居扩充。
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
    /// 混交丘林：白桦与橡树。
    Highland,
    /// 河谷。
    Riverbank,
    /// 湿地。
    Wetland,
    /// 赤砂漠：赤晶。
    RedSand,
    /// 蒸林：胶汁藤。
    SteamForest,
    /// 雪脊。
    SnowRidge,
    /// 砾滩。
    GravelFlat,
    /// 紫穗花坡：缓起伏草坡、紫花海、紫冠树与小岩丘。
    LavenderHills,
    /// 百花原：开阔平地，成片彩色花。
    FlowerPlain,
    /// 赤杉林：高大红褐树干，蕨类与高草。
    Redwood,
    /// 雨林水岸：高树、密草与岩峰。
    Rainforest,
    /// 疏林草地：树稀地平。
    Grove,
    /// 白桦林。
    BirchForest,
    /// 金叶林。
    GoldenWood,
}

/// 地形起伏：丘陵噪声保留的百分比，以及孤立岩丘的高度百分比。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relief {
    /// 丘陵起伏百分比。
    pub hills: i64,
    /// 岩丘百分比，0 表示没有。
    pub peaks: i64,
}

impl Biome {
    /// 全部生态。
    pub const ALL: [Biome; 18] = {
        use Biome::*;
        [
            Tundra,
            Taiga,
            Scrub,
            Meadow,
            Highland,
            Riverbank,
            Wetland,
            RedSand,
            SteamForest,
            SnowRidge,
            GravelFlat,
            LavenderHills,
            FlowerPlain,
            Redwood,
            Rainforest,
            Grove,
            BirchForest,
            GoldenWood,
        ]
    };

    /// 游戏里显示的中文名。
    pub fn name_zh(self) -> &'static str {
        use Biome::*;
        match self {
            Tundra => "冻原",
            Taiga => "针叶林",
            Scrub => "干草原",
            Meadow => "温润草原",
            Highland => "混交丘林",
            Riverbank => "河谷",
            Wetland => "湿地",
            RedSand => "赤砂漠",
            SteamForest => "蒸林",
            SnowRidge => "雪脊",
            GravelFlat => "砾滩",
            LavenderHills => "紫穗花坡",
            FlowerPlain => "百花原",
            Redwood => "赤杉林",
            Rainforest => "雨林水岸",
            Grove => "疏林草地",
            BirchForest => "白桦林",
            GoldenWood => "金叶林",
        }
    }

    /// 适合安家：出生点优先选这些。
    pub fn habitable(self) -> bool {
        use Biome::*;
        !matches!(
            self,
            Tundra | Scrub | Wetland | RedSand | SteamForest | SnowRidge | GravelFlat
        )
    }

    /// 地表与填充方块。
    pub fn ground(self, p: &Palette) -> (BlockId, BlockId) {
        use Biome::*;
        let l = |s: S| p.land.surface(s);
        let loam = p.land.topsoil_loam;
        match self {
            RedSand => (p.red_sand, p.red_sand),
            Tundra => (p.snow, p.dirt),
            Scrub => (l(S::DrySteppe), p.gravel),
            Meadow => (p.grass, loam),
            SteamForest => (p.grass, loam),
            Taiga => (l(S::Boreal), p.dirt),
            Highland => (l(S::Highland), p.dirt),
            Riverbank => (l(S::Riverbank), p.dirt),
            Wetland => (l(S::Wetland), p.dirt),
            SnowRidge => (l(S::SnowRidge), p.dirt),
            GravelFlat => (l(S::GravelFlat), p.gravel),
            LavenderHills => (l(S::Lavender), p.dirt),
            FlowerPlain => (l(S::Blossom), loam),
            Redwood => (l(S::Redwood), loam),
            Rainforest => (l(S::Rain), loam),
            Grove => (l(S::Grove), p.dirt),
            BirchForest => (l(S::Birch), p.dirt),
            GoldenWood => (l(S::Golden), p.dirt),
        }
    }

    /// 每千个地表列中的树木起点数。
    pub fn tree_permille(self) -> u64 {
        use Biome::*;
        match self {
            Tundra => 2,
            Taiga => 60,
            Scrub => 5,
            Meadow => 5,
            Highland => 45,
            Riverbank => 25,
            Wetland => 40,
            RedSand => 0,
            SteamForest => 130,
            SnowRidge => 1,
            GravelFlat => 3,
            LavenderHills => 6,
            FlowerPlain => 2,
            Redwood => 18,
            Rainforest => 55,
            Grove => 12,
            BirchForest => 28,
            GoldenWood => 18,
        }
    }

    /// 地形起伏。
    pub fn relief(self) -> Relief {
        use Biome::*;
        let (hills, peaks) = match self {
            Tundra => (60, 0),
            Taiga => (105, 0),
            Scrub => (80, 0),
            Meadow => (45, 0),
            Highland => (115, 0),
            Riverbank => (55, 0),
            Wetland => (30, 0),
            RedSand => (70, 30),
            SteamForest => (100, 30),
            SnowRidge => (125, 0),
            GravelFlat => (40, 0),
            LavenderHills => (75, 60),
            FlowerPlain => (30, 0),
            Redwood => (80, 0),
            Rainforest => (75, 100),
            Grove => (45, 0),
            BirchForest => (70, 0),
            GoldenWood => (90, 20),
        };
        Relief { hills, peaks }
    }
}
