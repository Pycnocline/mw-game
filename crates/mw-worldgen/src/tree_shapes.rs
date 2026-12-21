//! 树形与树种：每种生态长什么树。

use crate::biome::Biome;
use crate::land::Species;

/// 冠幅最大半径，区块要检查这么远的邻列。
pub const REACH: i64 = 4;

/// 树形。每种树按（相对树干顶的层高，半径）列出树冠。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 圆冠阔叶：森林、草原。
    Round,
    /// 塔形针叶：冻原、针叶林。
    Cone,
    /// 高大宽冠：蒸林。
    Tall,
    /// 低矮灌木。
    Shrub,
    /// 矮而宽：湿地。
    Squat,
    /// 两格见方的巨干，长针叶冠：赤杉。
    Giant,
    /// 短干大伞冠：紫冠树、疏林大树。
    Canopy,
    /// 两格见方的高干，顶上大冠：雨林。
    Jungle,
    /// 细高椭圆冠：白桦。
    Slender,
}

impl Shape {
    /// 全部树形。
    pub const ALL: [Shape; 9] = {
        use Shape::*;
        [
            Round, Cone, Tall, Shrub, Squat, Giant, Canopy, Jungle, Slender,
        ]
    };

    /// 该生态的树形，`h` 是这棵树自己的随机数。
    pub fn of(biome: Biome, h: u64) -> Shape {
        use Biome::*;
        let roll = h.rotate_left(36) % 10;
        match biome {
            Tundra | Taiga | SnowRidge => Shape::Cone,
            SteamForest => Shape::Tall,
            Scrub | GravelFlat => Shape::Shrub,
            Wetland => Shape::Squat,
            Redwood => Shape::Giant,
            Rainforest if roll < 3 => Shape::Jungle,
            Rainforest if roll < 6 => Shape::Tall,
            Rainforest => Shape::Squat,
            LavenderHills => Shape::Canopy,
            Grove if roll < 3 => Shape::Canopy,
            BirchForest => Shape::Slender,
            GoldenWood if roll < 6 => Shape::Slender,
            _ => Shape::Round,
        }
    }

    /// 树干高度范围：最小值与取值个数。
    pub fn trunk(self) -> (i64, u64) {
        match self {
            Shape::Round => (4, 3),
            Shape::Cone => (6, 4),
            Shape::Tall => (9, 5),
            Shape::Shrub => (2, 2),
            Shape::Squat => (3, 2),
            Shape::Giant => (16, 8),
            Shape::Canopy => (4, 3),
            Shape::Jungle => (13, 6),
            Shape::Slender => (6, 3),
        }
    }

    /// 树干横截面边长。
    pub fn width(self) -> i64 {
        if matches!(self, Shape::Giant | Shape::Jungle) {
            2
        } else {
            1
        }
    }

    /// 树冠各层：（相对树干顶的层高，半径），自下而上。
    #[rustfmt::skip]
    pub fn crown(self) -> &'static [(i64, i64)] {
        match self {
            Shape::Round => &[(-2, 2), (-1, 2), (0, 1), (1, 1)],
            Shape::Cone => &[(-5, 2), (-4, 2), (-3, 1), (-2, 2), (-1, 1), (0, 1), (1, 0)],
            Shape::Tall => &[(-3, 2), (-2, 3), (-1, 3), (0, 2), (1, 1)],
            Shape::Shrub => &[(0, 1), (1, 0)],
            Shape::Squat => &[(-1, 3), (0, 2), (1, 1)],
            Shape::Giant => &[
                (-9, 2), (-8, 3), (-7, 1), (-6, 3), (-5, 2), (-4, 3), (-3, 1), (-2, 2),
                (-1, 1), (0, 2), (1, 1), (2, 0),
            ],
            Shape::Canopy => &[(-1, 3), (0, 4), (1, 3), (2, 2), (3, 1)],
            Shape::Jungle => &[(-6, 2), (-1, 3), (0, 3), (1, 2), (2, 1)],
            Shape::Slender => &[(-3, 1), (-2, 2), (-1, 2), (0, 1), (1, 1), (2, 0)],
        }
    }
}

/// 树种。
pub fn species(biome: Biome, h: u64) -> Species {
    use Biome::*;
    let odd = h.rotate_left(20) & 1 == 0;
    match biome {
        Tundra | Taiga | SnowRidge => Species::Pine,
        SteamForest => Species::Steam,
        Highland | Grove if odd => Species::Birch,
        BirchForest => Species::Birch,
        Redwood => Species::Redwood,
        LavenderHills => Species::Violet,
        GoldenWood => Species::Golden,
        Rainforest => Species::Rain,
        _ => Species::Oak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowns_stay_within_reach_above_ground_and_cover_the_trunk() {
        for s in Shape::ALL {
            let (min, _) = s.trunk();
            assert!(s
                .crown()
                .iter()
                .all(|(_, r)| *r >= 0 && *r + s.width() - 1 <= REACH));
            let lowest = s.crown().iter().map(|(dy, _)| *dy).min().unwrap();
            assert!(min + lowest >= 1, "{s:?}：树冠不能低过地面");
            assert!(
                s.crown().iter().any(|(dy, _)| *dy >= 1),
                "{s:?}：树顶要有叶"
            );
        }
    }
}
