//! 水平移动：逐轴滑动、潜行防坠和低台阶上跳。

use crate::collide::{supported, sweep, Aabb};
use crate::config::PlayerConfig;
use crate::voxel::VoxelView;
use glam::{Vec2, Vec3};

pub struct Slide {
    pub pos: Vec3,
    /// x、z 两轴是否被挡住。
    pub blocked: [bool; 2],
}

/// 地面多斜还站得住：重力偏离格子正下方不超过约 35 度。
pub(crate) fn grips(down: Vec3) -> bool {
    down.y < -0.82
}

/// 一步的水平位移，折算成格子坐标。直格子原样返回。
pub(crate) fn stride<V: VoxelView + ?Sized>(v: &V, pos: Vec3, vel: Vec3, dt: f32) -> Vec2 {
    let pace = v.bend().map_or(Vec3::ONE, |b| b.pace(pos));
    Vec2::new(vel.x * pace.x, vel.z * pace.z) * dt
}

fn slide<V: VoxelView + ?Sized>(
    v: &V,
    cfg: &PlayerConfig,
    mut pos: Vec3,
    h: f32,
    d: Vec2,
    guard: bool,
) -> Slide {
    let mut blocked = [false; 2];
    for (i, axis) in [0usize, 2].into_iter().enumerate() {
        let want = d[i];
        let b = Aabb::from_feet(pos, cfg.radius, h);
        let mut got = sweep(v, &b, axis, want);
        if guard {
            // 潜行时不允许走到没有支撑的位置，按小步回缩。
            while got.abs() > 1e-5 {
                let mut off = Vec3::ZERO;
                off[axis] = got;
                if supported(v, &b.translated(off), cfg.step_height) {
                    break;
                }
                got = if got.abs() < 0.05 {
                    0.0
                } else {
                    got - 0.05 * got.signum()
                };
            }
        }
        pos[axis] += got;
        blocked[i] = (got - want).abs() > 1e-6;
    }
    Slide { pos, blocked }
}

/// 移动一步。被挡住且可行时，尝试抬高至多 `step_height`、前进、再落回地面。
pub fn move_horizontal<V: VoxelView + ?Sized>(
    v: &V,
    cfg: &PlayerConfig,
    pos: Vec3,
    h: f32,
    d: Vec2,
    guard: bool,
    can_step: bool,
) -> (Slide, bool) {
    let plain = slide(v, cfg, pos, h, d, guard);
    if !can_step || !(plain.blocked[0] || plain.blocked[1]) {
        return (plain, false);
    }
    let b = Aabb::from_feet(pos, cfg.radius, h);
    let lift = sweep(v, &b, 1, cfg.step_height);
    if lift <= 0.0 {
        return (plain, false);
    }
    let up = slide(v, cfg, pos + Vec3::Y * lift, h, d, guard);
    let b = Aabb::from_feet(up.pos, cfg.radius, h);
    let drop = sweep(v, &b, 1, -lift);
    let mut end = up.pos;
    end.y += drop;
    let gained = Vec2::new(end.x - pos.x, end.z - pos.z).length();
    let plain_gain = Vec2::new(plain.pos.x - pos.x, plain.pos.z - pos.z).length();
    // 必须真正落在支撑上，且比直接滑动走得更远。
    if drop > -lift + 1e-6 && gained > plain_gain + 1e-4 {
        return (
            Slide {
                pos: end,
                blocked: up.blocked,
            },
            true,
        );
    }
    (plain, false)
}
