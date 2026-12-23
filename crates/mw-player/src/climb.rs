//! 梯子：身体在可攀爬格里时不再下坠，跳跃或顶着墙走向上爬，潜行停住，否则慢慢滑下。

use crate::cell::{cell_at, CellVec};
use crate::collide::Aabb;
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::voxel::VoxelView;
use glam::DVec3;

/// 机器上的梯子离身体多近算抓得住，格。走过平台边缘时来得及抓住，不会直接掉下去。
const GRASP: f64 = 0.3;

/// 脚或腰所在的格可攀爬，或身体贴着机器上的梯子。
pub(crate) fn on_ladder<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> bool {
    let feet = DVec3::new(
        (body.min.x + body.max.x) / 2.0,
        body.min.y,
        (body.min.z + body.max.z) / 2.0,
    );
    let whole = [0.1, 1.0]
        .iter()
        .any(|&up| v.climbable(cell_at(feet + DVec3::Y * up)));
    whole || touches(v, body)
}

fn touches<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> bool {
    let reach = DVec3::new(GRASP, 0.0, GRASP);
    let near = Aabb {
        min: body.min - reach,
        max: body.max + reach,
    };
    let (lo, hi) = (cell_at(near.min), cell_at(near.max));
    let mut cells = (lo.x..=hi.x).flat_map(|x| {
        (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| CellVec::new(x, y, z)))
    });
    cells.any(|c| {
        let boxes = v.climb_boxes(c).into_iter();
        boxes
            .map(|b| b.translated(c.as_dvec3()))
            .any(|b| near.min.cmplt(b.max).all() && near.max.cmpgt(b.min).all())
    })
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
