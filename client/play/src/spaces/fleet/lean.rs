//! 坐在驾驶位上时镜头随车身倾斜：上下坡带着视线抬头低头，侧倾带着画面歪。
//!
//! 抬头低头直接改玩家的视角，准星和画面始终一致；侧倾只影响画面的上方。
//! 颠簸先抹平一小段时间，翻车时最多歪到 [`MOST`]。
use super::Yard;
use crate::game::VoxelGame;
use glam::{Quat, Vec3};

/// 抹平颠簸用的时间，秒。
const SOFT: f32 = 0.12;
/// 镜头最多跟着歪多少，弧度。
const MOST: f32 = 1.0;

/// 视线比这更陡时扶不正，免得画面打转。
const STEEP: f32 = 0.99;

/// 跟到哪了。
pub(super) struct Lean {
    /// 抹平后的车身上方，主世界方向。
    up: Vec3,
    /// 已经加进玩家视角的俯仰。
    pitch: f32,
}

impl Default for Lean {
    fn default() -> Self {
        Self {
            up: Vec3::Y,
            pitch: 0.0,
        }
    }
}

impl Lean {
    /// 车身上方此刻是 `body`，过了 `dt` 秒。
    fn follow(&mut self, body: Vec3, dt: f32) {
        let whole = Vec3::Y.angle_between(body);
        let side = Vec3::Y.cross(body).try_normalize();
        // 正好翻过来时往哪边都一样，保持原样。
        let Some(side) = side else {
            if body.y > 0.0 {
                self.ease(Vec3::Y, dt);
            }
            return;
        };
        self.ease(Quat::from_axis_angle(side, whole.min(MOST)) * Vec3::Y, dt);
    }

    fn ease(&mut self, to: Vec3, dt: f32) {
        let part = 1.0 - (-dt / SOFT).exp();
        self.up = self.up.lerp(to, part).try_normalize().unwrap_or(Vec3::Y);
    }

    /// 朝 `yaw` 看时，车身把视线抬高了多少。
    fn slope(&self, yaw: f32) -> f32 {
        let ahead = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
        (-self.up.dot(ahead)).atan2(self.up.y)
    }
}

impl Yard {
    /// 视线正前方是 `way` 时画面的上方。
    pub(super) fn leaning(&self, way: Vec3) -> Option<Vec3> {
        self.driving?;
        (self.lean.up - way * self.lean.up.dot(way)).try_normalize()
    }
}

impl VoxelGame {
    /// 镜头要不要随载具倾斜，设置页的开关。
    pub fn set_vehicle_tilt(&mut self, on: bool) {
        self.level_view = !on;
    }

    /// 画面的前方和上方，按设置决定要不要歪。不在载具上时原样返回。
    pub(in crate::spaces) fn tilted(&self, view: (Vec3, Vec3)) -> (Vec3, Vec3) {
        let host = &self.dim.spaces;
        let Some(yard) = host.yard.as_ref() else {
            return view;
        };
        if self.level_view {
            let on = host.rider.current();
            let craft = on.is_some_and(|key| yard.fleet.pose(key).is_some());
            // 站在甲板上视线照旧跟着车，只把画面扶正。
            return match craft && view.0.y.abs() < STEEP {
                true => (view.0, Vec3::Y),
                false => view,
            };
        }
        let way = self.player.look.direction();
        yard.leaning(way).map_or(view, |up| (way, up))
    }

    /// 每帧一次，在玩家转视角之前。
    pub(in crate::spaces) fn lean_view(&mut self, dt: f32) {
        let on = !self.level_view;
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let pose = yard.driving.and_then(|key| yard.fleet.shown(key));
        let look = &mut self.player.look;
        let Some(pose) = pose.filter(|_| on) else {
            // 离座的那一刻把加过的俯仰还回去。
            look.pitch -= std::mem::take(&mut yard.lean).pitch;
            return;
        };
        let body = pose.way_out([0.0, 1.0, 0.0]).map(|v| v as f32);
        yard.lean.follow(body.into(), dt);
        let pitch = yard.lean.slope(look.yaw);
        let limit = self.player.cfg.pitch_limit;
        look.pitch = (look.pitch + pitch - yard.lean.pitch).clamp(-limit, limit);
        yard.lean.pitch = pitch;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled(body: Vec3) -> Lean {
        let mut lean = Lean::default();
        for _ in 0..200 {
            lean.follow(body.normalize(), 1.0 / 60.0);
        }
        lean
    }

    #[test]
    fn going_uphill_looks_up_and_backwards_looks_down() {
        // 朝北上坡：车身上方往南倒。
        let lean = settled(Vec3::new(0.0, 1.0, 0.5));
        let up = 0.5f32.atan();
        assert!((lean.slope(0.0) - up).abs() < 1e-3);
        assert!((lean.slope(std::f32::consts::PI) + up).abs() < 1e-3);
        assert!(lean.slope(std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    }

    #[test]
    fn a_bump_is_softened_and_a_flip_is_limited() {
        let mut lean = Lean::default();
        lean.follow(Vec3::new(0.3, 1.0, 0.0).normalize(), 1.0 / 60.0);
        assert!(Vec3::Y.angle_between(lean.up) < 0.05);
        let lean = settled(Vec3::new(1.0, -1.0, 0.0));
        assert!((Vec3::Y.angle_between(lean.up) - MOST).abs() < 1e-3);
    }
}
