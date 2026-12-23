//! 准星点选用的方块形状。和网格取的是同一份盒子（[`Shape`] 与资源包模型），
//! 看到哪里就能点到哪里，空隙处点到后面的方块。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::hull::hull_seen;
use crate::parts::{connection_mask, parts_boxes};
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
    if let Some(boxes) = hull_seen(world, registry, pos) {
        return Some(boxes);
    }
    let def = registry.def(world.block(pos)?)?;
    let boxes: Vec<Aabb> = match &def.shape {
        Shape::Full => return None,
        Shape::Boxes(b) => b.to_vec(),
        Shape::Cross(b) => vec![*b],
        Shape::Parts(_) => parts_boxes(world, registry, pos)
            .iter()
            .map(|p| p.tilt.bounds(&p.aabb))
            .collect(),
    };
    if def.solid {
        return (!boxes.is_empty()).then_some(boxes);
    }
    hull(boxes).map(|h| vec![h])
}

fn hull(boxes: impl IntoIterator<Item = Aabb>) -> Option<Aabb> {
    boxes.into_iter().reduce(|a, b| {
        Aabb::new(
            std::array::from_fn(|i| a.min[i].min(b.min[i])),
            std::array::from_fn(|i| a.max[i].max(b.max[i])),
        )
    })
}

/// 线框分组，每组单独描一个轮廓。点选判定仍用 [`selection_boxes`]，这里只决定画法。
///
/// 带连接臂的形状（线缆、管道）为中心一组、每条已连接的臂各一组，组内只取外接盒，
/// 免得细节盒子的棱挤成一团。其他形状整个一组。整格返回 `None`。
pub fn outline_groups(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Vec<Aabb>>> {
    let def = registry.def(world.block(pos)?)?;
    let Shape::Parts(shape) = &def.shape else {
        return selection_boxes(world, registry, pos).map(|b| vec![b]);
    };
    let Some(arms) = shape.arms() else {
        return selection_boxes(world, registry, pos).map(|b| vec![b]);
    };
    let mask = connection_mask(world, registry, pos);
    let connected = (0..6)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| hull(arms.boxes[i].iter().map(|p| p.tilt.bounds(&p.aabb))));
    Some(
        hull(shape.boxes().iter().map(|b| b.tilt.bounds(&b.aabb)))
            .into_iter()
            .chain(connected)
            .map(|b| vec![b])
            .collect(),
    )
}

/// 视线核对用的遮挡盒：实心方块按登记的形状，非实心的不挡。
///
/// 整格原样返回（玻璃也挡）。非整格盒子缩在格内的面各收 1/32 作误差余量；
/// 贴着格边的面不收，相邻方块之间不会漏缝。整机的外形要看它属于哪一台，用 [`hull_sight`]。
pub fn sight_boxes(registry: &dyn BlockRegistry, id: BlockId) -> Vec<Aabb> {
    eased(registry.collision_boxes(id))
}

/// `pos` 属于有外形的整机时，这一格里挡视线的盒子；其他方块返回 `None`，照 [`sight_boxes`] 算。
pub fn hull_sight(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    hull_seen(world, registry, pos).map(|boxes| eased(&boxes))
}

fn eased(boxes: &[Aabb]) -> Vec<Aabb> {
    boxes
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
