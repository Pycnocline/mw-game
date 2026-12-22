//! 只转视角：按目标点算出偏航和俯仰，换成鼠标增量喂给玩家。

use super::{FrameInput, Rig};
use glam::{Vec2, Vec3};

impl Rig {
    /// 把准星移到世界里的一点上（只转视角，不按任何键）。
    pub fn aim(&mut self, point: [f32; 3]) {
        self.turn_to(point, false);
    }

    /// 同上，转的过程中右键一直按着。
    pub fn aim_holding(&mut self, point: [f32; 3]) {
        self.turn_to(point, true);
    }

    fn turn_to(&mut self, point: [f32; 3], holding: bool) {
        for _ in 0..4 {
            let eye = self.eye;
            let player = self.game.player();
            let to = Vec3::from_array(point) - eye;
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.0).rem_euclid(turn) - turn / 2.0;
            let delta = Vec2::new(dyaw, player.look.pitch - pitch) / 0.0022;
            self.frame(FrameInput {
                mouse_delta: delta,
                use_held: holding,
                ..Default::default()
            });
        }
    }
}
