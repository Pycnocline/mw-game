//! 身体怎么站：脚贴着脚下的地面，换空间时平滑地转过去。
//!
//! 只影响画面。别处量朝向都用格子里的水平角；格子一换，水平角和地面的朝向一起跳，
//! 这里把两边的跳变抵掉，剩下的歪斜慢慢扶正，步子和扭头的动作不会被打断。
use glam::Quat;

/// 一帧里地面转过这么多就当作换了地面，弧度。
const JUMP: f32 = 0.2;
/// 扶正用的时间常数，秒。
const SOFT: f32 = 0.15;

/// 一个人的站姿，每人一份。
#[derive(Clone, Copy, Debug, Default)]
pub struct Footing {
    last: Option<Shown>,
    /// 格子里的水平角减去交出去的水平角。
    offset: f32,
    /// 还没扶正的歪斜，外层世界的转动。
    lean: Quat,
}

#[derive(Clone, Copy, Debug)]
struct Shown {
    ground: Quat,
    turn: Quat,
    yaw: f32,
}

impl Footing {
    /// 过了 `dt` 秒。`ground` 是脚下格子在外层世界的朝向，主世界是不转；`yaw` 是格子里的水平角。
    /// 交出画面用的地面朝向，和配合它的水平角。
    pub fn follow(&mut self, ground: Quat, yaw: f32, dt: f32) -> (Quat, f32) {
        match self.last {
            Some(last) if last.ground.angle_between(ground) > JUMP => {
                self.offset = yaw - last.yaw;
                let base = ground * Quat::from_rotation_y(-self.offset);
                self.lean = (last.turn * base.inverse()).normalize();
            }
            _ => {
                let part = 1.0 - (-dt.max(0.0) / SOFT).exp();
                self.lean = self.lean.slerp(Quat::IDENTITY, part);
            }
        }
        let turn = (self.lean * ground * Quat::from_rotation_y(-self.offset)).normalize();
        let yaw = yaw - self.offset;
        self.last = Some(Shown { ground, turn, yaw });
        (turn, yaw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use std::f32::consts::{FRAC_PI_2, PI};

    /// 整个人在外层世界的朝向。
    fn body((turn, yaw): (Quat, f32)) -> Quat {
        turn * Quat::from_rotation_y(-yaw)
    }

    #[test]
    fn switching_ground_does_not_jump_and_ends_upright() {
        // 环的格子相对主世界横过来、再侧翻一些；同一个人在两边的水平角差四分之一圈。
        let ring = Quat::from_rotation_z(0.6) * Quat::from_rotation_y(FRAC_PI_2);
        let mut footing = Footing::default();
        let before = footing.follow(Quat::IDENTITY, 0.3, 0.01);
        let at = footing.follow(ring, 0.3 + FRAC_PI_2, 0.01);
        assert!(body(before).angle_between(body(at)) < 1e-3);
        assert!((before.1 - at.1).abs() < 1e-5, "步子看到的水平角不跳");
        let mut last = body(at);
        for _ in 0..200 {
            let now = body(footing.follow(ring, 0.3 + FRAC_PI_2, 0.01));
            assert!(last.angle_between(now) < 0.06);
            last = now;
        }
        let want = ring * Quat::from_rotation_y(-0.3 - FRAC_PI_2);
        assert!(last.angle_between(want) < 1e-2);
    }

    #[test]
    fn a_lap_around_the_ring_keeps_the_head_inward() {
        let mut footing = Footing::default();
        for i in 0..=1000 {
            let ground = Quat::from_rotation_z(i as f32 / 1000.0 * 2.0 * PI);
            let (turn, yaw) = footing.follow(ground, 1.0, 0.016);
            assert!((turn * Vec3::Y).distance(ground * Vec3::Y) < 1e-3);
            assert!((yaw - 1.0).abs() < 1e-5);
        }
    }
}
