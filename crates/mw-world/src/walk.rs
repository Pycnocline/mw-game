//! 移动时的碰撞外形：台阶、楼梯按实际盒子，栅栏和关着的栅栏门高一格半，梯子可攀爬。
//!
//! 其余实心方块仍按整格走，和不认识外形的权威端保持一致。

use crate::state::{Aabb, StateKind, UNITS};
use crate::{BlockAccess, BlockPos, BlockRegistry};

/// 栅栏的挡人高度（1/32 格）：跳不过去。
const BARRIER: u8 = UNITS + UNITS / 2;

/// 挡人高度超过一格的方块：栅栏与关着的栅栏门。
pub fn is_barrier(name: &str) -> bool {
    name.starts_with("base:fence_") && !name.ends_with("_open")
}

/// 可以顺着爬的方块。
pub fn is_climbable(name: &str) -> bool {
    name == "base:ladder_wood" || name.starts_with("base:ladder_wood:")
}

/// 把挡人盒子拉到栅栏高度。
pub fn raise_barrier(b: Aabb) -> Aabb {
    Aabb::new([b.min[0], 0, b.min[2]], [b.max[0], BARRIER, b.max[2]])
}

/// 按实际盒子挡人的单格摆件与薄板。
fn is_fitted(name: &str) -> bool {
    let name = name.strip_suffix("_open").unwrap_or(name);
    [
        "base:stool",
        "base:table",
        "base:chair",
        "base:hatch_wood",
        "base:curtain",
    ]
    .contains(&name)
}

/// `pos` 处挡身体的盒子。`None` 表示按整格处理（含空气、液体与未加载）。
pub fn walk_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    let id = world.block(pos)?;
    let def = registry.def(id).filter(|d| d.solid)?;
    if is_barrier(&def.name) {
        let boxes = crate::selection_boxes(world, registry, pos)?;
        return Some(boxes.into_iter().map(raise_barrier).collect());
    }
    let partial = is_fitted(&def.name)
        || def
            .state
            .is_some_and(|s| matches!(s.kind, StateKind::Slab | StateKind::Stairs));
    partial.then(|| registry.collision_boxes(id).to_vec())
}
