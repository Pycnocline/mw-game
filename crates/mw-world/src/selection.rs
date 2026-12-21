//! 准星点选用的方块形状。和网格取的是同一份盒子（[`Shape`] 与资源包模型），
//! 看到哪里就能点到哪里，空隙处点到后面的方块。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::parts::parts_boxes;
use crate::state::{Aabb, Shape, UNITS};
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

/// 视线核对用的遮挡盒：实心方块按登记的形状，非实心的不挡。
///
/// 整格原样返回（玻璃也挡）。非整格盒子缩在格内的面各收 1/32 作误差余量；
/// 贴着格边的面不收，相邻方块之间不会漏缝。
pub fn sight_boxes(registry: &dyn BlockRegistry, id: BlockId) -> Vec<Aabb> {
    registry
        .collision_boxes(id)
        .iter()
        .map(|b| {
            Aabb::new(
                b.min.map(|v| if v == 0 { 0 } else { v + 1 }),
                b.max.map(|v| if v == UNITS { v } else { v - 1 }),
            )
        })
        .filter(|b| (0..3).all(|i| b.min[i] < b.max[i]))
        .collect()
}
