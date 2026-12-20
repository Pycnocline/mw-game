//! 触达距离与视线：以权威眼位为准，射线复用 `mw-player`。

use glam::{IVec3, Vec3};
use mw_player::{raycast, Medium, PlayerConfig, VoxelView};
use mw_runtime::action::Reject;

/// 拾取的触达距离，米。
pub const PICKUP_REACH: f32 = 2.5;

/// 方块操作的触达距离，米，取 `mw-player` 的交互距离。
pub fn block_reach() -> f32 {
    PlayerConfig::default().reach
}

/// 视线目标的含义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// 目标是被作用的实心方块，射线首个命中必须就是它。
    Block,
    /// 目标是要放入的空格，射线首个命中的方块必须与它相邻（贴面）。
    Place,
}

fn center(pos: [i32; 3]) -> Vec3 {
    IVec3::from_array(pos).as_vec3() + Vec3::splat(0.5)
}

/// 眼位到方块中心的距离不超过触达距离。
pub fn check_reach(eye: [f32; 3], target: [i32; 3], limit: f32) -> Result<(), Reject> {
    let d = (center(target) - Vec3::from_array(eye)).length();
    if d.is_finite() && d <= limit {
        Ok(())
    } else {
        Err(Reject::OutOfReach)
    }
}

/// 拾取：权威位置到掉落位置的距离不超过 [`PICKUP_REACH`]。
pub fn check_pickup(player: [f32; 3], drop: [f32; 3]) -> Result<(), Reject> {
    let d = (Vec3::from_array(drop) - Vec3::from_array(player)).length();
    if d.is_finite() && d <= PICKUP_REACH {
        Ok(())
    } else {
        Err(Reject::OutOfReach)
    }
}

struct Solid<'a>(&'a dyn Fn([i32; 3]) -> bool);

impl VoxelView for Solid<'_> {
    fn medium(&self, cell: IVec3) -> Medium {
        if (self.0)(cell.to_array()) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
}

/// 视线：从眼位沿射线走 `solid`，首个命中符合 `mode` 才通过，否则 `NoLineOfSight`。
/// 射线长度为眼位到目标中心的距离（放置再加一格余量）；先过 [`check_reach`] 再调用。
pub fn check_sight(
    eye: [f32; 3],
    target: [i32; 3],
    mode: Sight,
    solid: &dyn Fn([i32; 3]) -> bool,
) -> Result<(), Reject> {
    let origin = Vec3::from_array(eye);
    let to = center(target) - origin;
    // 放置时被点的实心方块在目标之后，射线要多走一格。
    let slack = match mode {
        Sight::Block => 1e-3,
        Sight::Place => 1.75,
    };
    let hit = raycast(&Solid(solid), origin, to, to.length() + slack);
    let ok = hit.is_some_and(|h| match mode {
        Sight::Block => h.cell.to_array() == target,
        Sight::Place => h.cell.to_array() != target && h.adjacent().to_array() == target,
    });
    if ok {
        Ok(())
    } else {
        Err(Reject::NoLineOfSight)
    }
}

/// 触达加视线，一次核对。
pub fn check_aim(
    eye: [f32; 3],
    target: [i32; 3],
    mode: Sight,
    solid: &dyn Fn([i32; 3]) -> bool,
) -> Result<(), Reject> {
    check_reach(eye, target, block_reach())?;
    check_sight(eye, target, mode, solid)
}
