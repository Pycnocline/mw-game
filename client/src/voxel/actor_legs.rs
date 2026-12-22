//! 盒子造型生物的腿：大的四条，小的两条，走动时对角交替摆。

use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::drops::push_box;
use crate::voxel::mesh::MeshPart;

/// 半身宽不到这个数的按两条腿画。
const TWO_LEGS_BELOW: f32 = 0.3;

/// 腿长占身高的比例。
pub(crate) const LEG_SHARE: f32 = 0.3;

/// 在 `feet`（区块内坐标）上按 `yaw` 画腿。腿分上下两节小盒子沿摆角排开。
pub(crate) fn push_legs(
    out: &mut MeshPart,
    feet: [f32; 3],
    a: &ActorRenderInstance,
    yaw: f32,
    anim: &ActorAnim,
    tile: u16,
    light: [u8; 2],
) {
    let length = a.height * LEG_SHARE + a.height * 0.05;
    let thick = a.half_width * 0.24;
    let (s, c) = yaw.sin_cos();
    let spread = a.half_width * 0.6;
    let reach: &[f32] = if a.half_width < TWO_LEGS_BELOW {
        &[0.0]
    } else {
        &[0.8, -0.8]
    };
    for &front in reach {
        for side in [-1.0_f32, 1.0] {
            // 对角的两条腿同相。
            let dir = if front < 0.0 { -side } else { side };
            let (swing_s, swing_c) = (dir * anim.leg).sin_cos();
            for k in 0..3 {
                let down = length * (k as f32 + 0.5) / 3.0;
                let ahead = front * a.half_width + down * swing_s;
                let across = side * spread;
                let centre = [
                    feet[0] + s * ahead + c * across,
                    feet[1] + length - down * swing_c,
                    feet[2] + c * ahead - s * across,
                ];
                push_box(
                    out,
                    centre,
                    [thick, length / 6.0, thick],
                    0.0,
                    [tile; 6],
                    light,
                );
            }
        }
    }
}
