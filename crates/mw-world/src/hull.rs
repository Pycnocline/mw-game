//! 整机的真实外形：每一格里有哪些盒子挡身体、哪些盒子能顺着爬。
//!
//! 整机占的格子由 [`crate::body`] 管，这里只管格子里面。罐体、平台、护栏按盒子拼出来，
//! 空着的地方人能走、准星能穿过去。盒子只存朝北的一份，别的朝向读的时候再转。
//! 没有外形的整机照旧每格都是实心。

use std::collections::BTreeMap;
use std::sync::Arc;

use mw_coord::delta3;

use crate::block::{BlockId, BlockRegistry};
use crate::body::{home_of, turned};
use crate::coords::BlockPos;
use crate::state::{Aabb, UNITS};
use crate::world::BlockAccess;

/// 一格里的盒子，单位 1/32 格。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HullCell {
    /// 挡身体的盒子，梯子也在内。
    pub solid: Vec<Aabb>,
    /// 其中能爬的盒子。
    pub climb: Vec<Aabb>,
    /// 会动的部件停着时的盒子：准星点得中、挡视线，不挡身体。
    pub moving: Vec<Aabb>,
}

/// 一台整机的外形，格子按朝北时相对主格的偏移记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hull {
    cells: Arc<BTreeMap<[i32; 3], HullCell>>,
    turn: u8,
}

impl Hull {
    /// 朝北的外形。没列出的格子是空的。
    pub fn new(cells: BTreeMap<[i32; 3], HullCell>) -> Self {
        Self {
            cells: Arc::new(cells),
            turn: 0,
        }
    }

    /// 同一外形转到第 `turn` 个朝向（0 北、1 东、2 南、3 西）。
    pub fn facing(&self, turn: u8) -> Self {
        Self {
            cells: self.cells.clone(),
            turn: turn % 4,
        }
    }

    /// 偏移 `at`（世界方向）那一格挡身体的盒子。
    pub fn solid(&self, at: [i32; 3]) -> Vec<Aabb> {
        self.read(at, |c| &c.solid)
    }

    /// 偏移 `at`（世界方向）那一格能爬的盒子。
    pub fn climb(&self, at: [i32; 3]) -> Vec<Aabb> {
        self.read(at, |c| &c.climb)
    }

    /// 偏移 `at`（世界方向）那一格准星点得中的盒子：挡身体的加上会动的。
    pub fn seen(&self, at: [i32; 3]) -> Vec<Aabb> {
        let mut boxes = self.solid(at);
        boxes.extend(self.read(at, |c| &c.moving));
        boxes
    }

    fn read(&self, at: [i32; 3], pick: impl Fn(&HullCell) -> &Vec<Aabb>) -> Vec<Aabb> {
        let cell = self.cells.get(&turned(at, 4 - self.turn));
        let boxes = cell.map_or(&[][..], |c| pick(c));
        boxes.iter().map(|b| turned_box(*b, self.turn)).collect()
    }
}

/// 把朝北的格内盒子转到第 `turn` 个朝向，绕格子中心转。
fn turned_box(b: Aabb, turn: u8) -> Aabb {
    let ([x0, y0, z0], [x1, y1, z1]) = (b.min, b.max);
    let f = |v: u8| UNITS - v;
    match turn {
        0 => b,
        1 => Aabb::new([f(z1), y0, x0], [f(z0), y1, x1]),
        2 => Aabb::new([f(x1), y0, f(z1)], [f(x0), y1, f(z0)]),
        _ => Aabb::new([z0, y0, f(x1)], [z1, y1, f(x0)]),
    }
}

/// 登记了外形的整机占着 `pos` 时，返回外形和这一格相对主格的偏移。
fn worn<'r>(
    world: &dyn BlockAccess,
    registry: &'r dyn BlockRegistry,
    pos: BlockPos,
) -> Option<(&'r Hull, [i32; 3])> {
    registry.body(world.block(pos)?)?;
    let (home, block): (BlockPos, BlockId) = home_of(world, registry, pos)?;
    let hull = registry.def(block)?.hull.as_ref()?;
    Some((
        hull,
        delta3([pos.x, pos.y, pos.z], [home.x, home.y, home.z]),
    ))
}

/// `pos` 属于有外形的整机时，这一格里挡身体的盒子，可能一个也没有。
/// 其他方块返回 `None`。
pub fn hull_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    worn(world, registry, pos).map(|(hull, at)| hull.solid(at))
}

/// 同 [`hull_boxes`]，再加上会动的部件，点选和视线用。
pub(crate) fn hull_seen(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    worn(world, registry, pos).map(|(hull, at)| hull.seen(at))
}

/// `pos` 这一格里属于整机梯子的盒子，没有就是空的。
pub fn climb_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Vec<Aabb> {
    worn(world, registry, pos).map_or_else(Vec::new, |(hull, at)| hull.climb(at))
}
