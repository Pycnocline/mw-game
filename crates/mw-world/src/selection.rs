//! 准星点选用的方块形状。和网格取的是同一份盒子（[`Shape`] 与资源包模型），
//! 看到哪里就能点到哪里，空隙处点到后面的方块。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::parts::parts_boxes;
use crate::state::{Aabb, Shape};
use crate::world::BlockAccess;

/// 方块 `pos` 可点选的盒子，单位 1/32 格。整格（含区块未加载）返回 `None`。
///
/// 线缆和管道含已连接的臂。不实心的方块（花草、火把）取各盒子的外接盒，细十字不至于点不中。
pub fn selection_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    let def = registry.def(world.block(pos)?)?;
    let boxes: Vec<Aabb> = match &def.shape {
        Shape::Full => return None,
        Shape::Boxes(b) => b.to_vec(),
        Shape::Parts(_) => parts_boxes(world, registry, pos)
            .iter()
            .map(|p| p.tilt.bounds(&p.aabb))
            .collect(),
    };
    if def.solid {
        return (!boxes.is_empty()).then_some(boxes);
    }
    let hull = boxes.into_iter().reduce(|a, b| {
        Aabb::new(
            std::array::from_fn(|i| a.min[i].min(b.min[i])),
            std::array::from_fn(|i| a.max[i].max(b.max[i])),
        )
    });
    hull.map(|h| vec![h])
}

/// 是否整格实心且不透明，即一定挡住视线。线缆、门、半砖、玻璃都不算。
pub fn fills_cell(registry: &dyn BlockRegistry, id: BlockId) -> bool {
    registry.is_opaque(id) && registry.collision_boxes(id) == [Aabb::FULL]
}
