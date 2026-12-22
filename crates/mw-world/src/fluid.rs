//! 流体查询：液位、表面高度和流向，供玩家浮游、渲染和取水使用。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::fluid_def::FluidInfo;
use crate::world::BlockAccess;

/// 源方块的表面高度（占一格的比例），略低于满格，水面与方块顶面之间留出可见的落差。
pub const SOURCE_HEIGHT: f32 = 0.875;

/// 液位对应的表面高度。
pub fn level_height(level: u8) -> f32 {
    level as f32 * SOURCE_HEIGHT / 8.0
}

/// `above` 压在液面上时，液面会不会贴着它：整格的透明方块（冰、玻璃）会，
/// 不然中间留一条缝，从侧面看得穿。
pub fn lifts_surface(registry: &dyn BlockRegistry, above: BlockId) -> bool {
    registry.is_translucent(above)
        && registry.is_visible(above)
        && !registry.is_partial(above)
        && registry.fluid(above).is_none()
}

/// 该格的流体，非流体或未加载时为 `None`。
pub fn fluid_at(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<FluidInfo> {
    world.block(pos).and_then(|id| registry.fluid(id))
}

/// 上方同类流体覆盖时，这一格被填满。
pub fn is_full(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
    info: FluidInfo,
) -> bool {
    fluid_at(world, registry, pos.offset([0, 1, 0])).is_some_and(|a| a.kind == info.kind)
}

/// 该格流体表面的世界高度（y 坐标）。上方有同类流体时为这一格的顶面。
pub fn surface_y(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<f32> {
    let info = fluid_at(world, registry, pos)?;
    let h = if is_full(world, registry, pos, info) {
        1.0
    } else {
        level_height(info.level)
    };
    Some(pos.y as f32 + h)
}

/// 某点是否浸在流体里：点在流体格内且低于表面。返回流体信息。
pub fn submerged_in(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    point: [f32; 3],
) -> Option<FluidInfo> {
    let pos = BlockPos::new(
        point[0].floor() as i32,
        point[1].floor() as i32,
        point[2].floor() as i32,
    );
    let top = surface_y(world, registry, pos)?;
    (point[1] < top)
        .then(|| fluid_at(world, registry, pos))
        .flatten()
}

/// 水平流向（未归一化的方向和强度）：朝液位更低的邻格，邻格为空气时视为最低。
/// 玩家和物品在流水中据此被推动；静止的水池为零。
pub fn flow_vector(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> [f32; 2] {
    let Some(info) = fluid_at(world, registry, pos) else {
        return [0.0, 0.0];
    };
    let own = if is_full(world, registry, pos, info) {
        8
    } else {
        info.level as i32
    };
    let mut v = [0.0f32; 2];
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let n = pos.offset([dx, 0, dz]);
        let Some(id) = world.block(n) else { continue };
        let other = match registry.fluid(id) {
            Some(f) if f.kind == info.kind => f.level as i32,
            Some(_) => continue,
            None if registry.is_solid(id) => continue,
            None => 0,
        };
        let drop = (own - other) as f32;
        v[0] += dx as f32 * drop;
        v[1] += dz as f32 * drop;
    }
    v
}

/// 流水最快带着东西走多快，格每秒。
pub const FASTEST_DRIFT: f32 = 1.6;

/// 这一格的流水带着人和物品往哪边走、走多快，格每秒；静水为零。水面的画法也用它，
/// 看见的流向和被推动的方向才一致。
pub fn drift(world: &dyn BlockAccess, registry: &dyn BlockRegistry, pos: BlockPos) -> [f32; 2] {
    // 流向强度按液位差累加，相邻液位差一档的直渠是 0.8。
    let v = flow_vector(world, registry, pos).map(|v| v * 0.4);
    let speed = v[0].hypot(v[1]);
    v.map(|v| v * (FASTEST_DRIFT / speed.max(FASTEST_DRIFT)))
}

/// 流体方块是否可被新流体占据：空气和其他不实心的非流体方块。
pub fn replaceable(registry: &dyn BlockRegistry, id: BlockId) -> bool {
    !registry.is_solid(id) && registry.fluid(id).is_none()
}
