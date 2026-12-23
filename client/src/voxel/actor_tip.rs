//! 整只生物绕脚底歪一下、下沉或缩小：出手时前扑，被打死时侧倒淡出。在网格生成之后转顶点，什么造型都适用。

use crate::voxel::vertex::ChunkVertex;
use glam::{Quat, Vec3};

/// 一只生物这一帧整体歪多少与淡出下沉量；默认站直原尺寸。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tip {
    /// 朝面向的方向前倾，弧度。
    pub lean: f32,
    /// 绕面向的方向侧倒，弧度。
    pub roll: f32,
    /// 倒地后的竖直下沉量，格。
    pub sink: f32,
    /// 缩小比例（`0.0` 原尺寸，`0.85` 缩至 15%）。
    pub shrink: f32,
}

/// 把 `vertices` 绕脚底 `feet` 转过去，再按 `shrink` 缩小并按 `sink` 下沉；`yaw` 是生物的面向。
pub(super) fn tip(vertices: &mut [ChunkVertex], feet: [f32; 3], yaw: f32, by: Tip) {
    if by == Tip::default() {
        return;
    }
    let (s, c) = yaw.sin_cos();
    let turn = Quat::from_axis_angle(Vec3::new(c, 0.0, -s), by.lean)
        * Quat::from_axis_angle(Vec3::new(s, 0.0, c), by.roll);
    let scale = (1.0 - by.shrink).clamp(0.05, 1.0);
    let feet = Vec3::from(feet);
    let shift = Vec3::new(0.0, -by.sink, 0.0);
    for v in vertices {
        let local = (Vec3::from(v.pos) - feet) * scale;
        v.pos = (feet + turn * local + shift).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vert(pos: [f32; 3]) -> ChunkVertex {
        ChunkVertex {
            pos,
            normal: 0,
            u: 0,
            v: 0,
            tile: 0,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        }
    }

    #[test]
    fn default_tip_leaves_vertices_unchanged() {
        let mut vs = [vert([1.0, 2.0, 3.0])];
        tip(&mut vs, [1.0, 1.0, 3.0], 0.0, Tip::default());
        assert_eq!(vs[0].pos, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn roll_sink_and_shrink_transform_around_feet() {
        let feet = [0.0, 1.0, 0.0];
        let mut vs = [vert([0.0, 2.0, 0.0])];
        tip(
            &mut vs,
            feet,
            0.0,
            Tip {
                lean: 0.0,
                roll: std::f32::consts::FRAC_PI_2,
                sink: 0.3,
                shrink: 0.5,
            },
        );
        assert!(vs[0].pos[0].abs() - 0.5 < 1e-4, "x={}", vs[0].pos[0]);
        assert!((vs[0].pos[1] - 0.7).abs() < 1e-4, "y={}", vs[0].pos[1]);
        assert!(vs[0].pos[2].abs() < 1e-4, "z={}", vs[0].pos[2]);
    }
}
