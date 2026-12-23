//! 整只生物绕脚底歪一下：出手时前扑，被打死时侧倒。在网格生成之后转顶点，什么造型都适用。

use crate::voxel::vertex::ChunkVertex;
use glam::{Quat, Vec3};

/// 一只生物这一帧整体歪多少，弧度；默认站直。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tip {
    /// 朝面向的方向前倾。
    pub lean: f32,
    /// 绕面向的方向侧倒。
    pub roll: f32,
}

/// 把 `vertices` 绕脚底 `feet` 转过去；`yaw` 是生物的面向。
pub(super) fn tip(vertices: &mut [ChunkVertex], feet: [f32; 3], yaw: f32, by: Tip) {
    if by == Tip::default() {
        return;
    }
    let (s, c) = yaw.sin_cos();
    let turn = Quat::from_axis_angle(Vec3::new(c, 0.0, -s), by.lean)
        * Quat::from_axis_angle(Vec3::new(s, 0.0, c), by.roll);
    let feet = Vec3::from(feet);
    for v in vertices {
        v.pos = (feet + turn * (Vec3::from(v.pos) - feet)).to_array();
    }
}
