//! 梯子：身体在可攀爬格里时不再下坠，跳跃或顶着墙走向上爬，潜行停住，否则慢慢滑下。

use crate::cell::cell_at;
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::voxel::VoxelView;
use glam::DVec3;

/// 脚或腰所在的格可攀爬。
pub(crate) fn on_ladder<V: VoxelView + ?Sized>(v: &V, feet: DVec3) -> bool {
    [0.1, 1.0]
        .iter()
        .any(|&up| v.climbable(cell_at(feet + DVec3::Y * up)))
}

/// 梯子上的竖直速度；`pushing` 表示上一步想走但被挡住了。
pub(crate) fn speed(c: &PlayerConfig, i: &MoveInput, pushing: bool) -> f32 {
    if i.jump || pushing {
        c.climb_speed
    } else if i.sneak {
        0.0
    } else {
        -c.climb_speed
    }
}
