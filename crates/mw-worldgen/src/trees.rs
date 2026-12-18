//! 树木。起点只由种子和列坐标决定，邻近区块各自写入落在自己范围内的部分。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::land::Species;
use crate::terrain::SEA_LEVEL;

/// 冠幅最大半径，区块要检查这么远的邻列。
const REACH: i64 = 3;

/// 树形。每种树按（相对树顶的层高，半径）列出树冠，半径达到 3 或 2 的层削去四角。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 圆冠阔叶：森林、草原。
    Round,
    /// 塔形针叶：苔原、针叶林。
    Cone,
    /// 高大宽冠：蒸林。
    Tall,
    /// 低矮灌木：灌丛。
    Shrub,
    /// 矮而宽：湿地。
    Squat,
}

impl Shape {
    pub fn of(biome: Biome) -> Shape {
        match biome {
            Biome::Tundra | Biome::Taiga | Biome::SnowRidge => Shape::Cone,
            Biome::SteamForest => Shape::Tall,
            Biome::Scrub | Biome::GravelFlat => Shape::Shrub,
            Biome::Wetland => Shape::Squat,
            _ => Shape::Round,
        }
    }

    /// 树干高度范围：最小值与取值个数。
    fn trunk(self) -> (i64, u64) {
        match self {
            Shape::Round => (4, 3),
            Shape::Cone => (6, 4),
            Shape::Tall => (9, 5),
            Shape::Shrub => (2, 2),
            Shape::Squat => (3, 2),
        }
    }

    /// 树冠各层：（相对树干顶的层高，半径），自下而上。
    pub fn crown(self) -> &'static [(i64, i64)] {
        match self {
            Shape::Round => &[(-2, 2), (-1, 2), (0, 1), (1, 1)],
            Shape::Cone => &[(-5, 2), (-4, 2), (-3, 1), (-2, 2), (-1, 1), (0, 1), (1, 0)],
            Shape::Tall => &[(-4, 3), (-3, 3), (-2, 3), (-1, 2), (0, 2), (1, 1)],
            Shape::Shrub => &[(0, 1), (1, 1)],
            Shape::Squat => &[(-1, 2), (0, 2), (1, 1)],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    pub x: i64,
    pub z: i64,
    pub base_y: i64,
    pub trunk: i64,
    pub shape: Shape,
    pub species: Species,
}

#[derive(Clone, Debug, Default)]
pub struct TreeStage;

fn candidate(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let biome = ctx.climate.biome(ctx.seed, x, z);
    let h = hash2(ctx.seed, 0x501, x, z);
    if below(h, 1000) >= biome.tree_permille() {
        return None;
    }
    let y = ctx.height.surface(ctx.seed, x, z);
    let gentle = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .all(|(dx, dz)| (ctx.height.surface(ctx.seed, x + dx, z + dz) - y).abs() <= 2);
    let shape = Shape::of(biome);
    let (min, count) = shape.trunk();
    (y > SEA_LEVEL + 1 && y < 150 && gentle).then(|| Tree {
        x,
        z,
        base_y: y,
        trunk: min + below(h.rotate_left(24), count) as i64,
        shape,
        species: species(biome, h),
    })
}

/// 树种：针叶带用松，蒸林用蒸林树，高地一半白桦一半橡树，其余橡树。
fn species(biome: Biome, h: u64) -> Species {
    match biome {
        Biome::Tundra | Biome::Taiga | Biome::SnowRidge => Species::Pine,
        Biome::SteamForest => Species::Steam,
        Biome::Highland if h.rotate_left(20) & 1 == 0 => Species::Birch,
        _ => Species::Oak,
    }
}

/// 该列是否有树。相邻两列不同时长树：后者让位。
pub fn tree_at(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let t = candidate(ctx, x, z)?;
    let blocked = [(-1, 0), (0, -1), (-1, -1), (1, -1)]
        .iter()
        .any(|(dx, dz)| candidate(ctx, x + dx, z + dz).is_some());
    (!blocked).then_some(t)
}

impl Stage for TreeStage {
    fn name(&self) -> &'static str {
        "trees"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        let wood = |s: Species| p.land.wood(s, (p.log, p.leaves));
        for z in oz - REACH..oz + SIZE + REACH {
            for x in ox - REACH..ox + SIZE + REACH {
                let Some(t) = tree_at(ctx, x, z) else {
                    continue;
                };
                if t.base_y + t.trunk + 2 < oy || t.base_y - 6 >= oy + SIZE {
                    continue;
                }
                let top = t.base_y + t.trunk;
                let (log, leaves) = wood(t.species);
                for &(dy, r) in t.shape.crown() {
                    for dz in -r..=r {
                        for dx in -r..=r {
                            let corner = dx.abs() == r && dz.abs() == r && r >= 2;
                            let (bx, by, bz) = (t.x + dx, top + dy, t.z + dz);
                            if !corner && chunk.get(bx, by, bz) == Some(p.air) {
                                chunk.set(bx, by, bz, leaves);
                            }
                        }
                    }
                }
                for y in t.base_y + 1..=top {
                    if chunk
                        .get(t.x, y, t.z)
                        .is_some_and(|b| b == p.air || b == leaves)
                    {
                        chunk.set(t.x, y, t.z, log);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_has_a_shape_and_crowns_stay_within_reach() {
        use Biome::*;
        for b in [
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
        ] {
            let s = Shape::of(b);
            assert!(s.crown().iter().all(|(_, r)| (0..=REACH).contains(r)));
            assert!(s.trunk().1 > 0);
        }
        assert_ne!(Shape::of(Taiga), Shape::of(Highland));
        assert_ne!(Shape::of(SteamForest), Shape::of(Highland));
    }

    #[test]
    fn crown_layers_sit_above_the_ground_and_end_above_the_trunk_top() {
        for s in [
            Shape::Round,
            Shape::Cone,
            Shape::Tall,
            Shape::Shrub,
            Shape::Squat,
        ] {
            let (min, _) = s.trunk();
            let lowest = s.crown().iter().map(|(dy, _)| *dy).min().unwrap();
            assert!(min + lowest >= 1, "{s:?}：树冠不能低过地面");
            assert!(
                s.crown().iter().any(|(dy, _)| *dy >= 1),
                "{s:?}：树顶要有叶"
            );
        }
    }
}
