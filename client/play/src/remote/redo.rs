//! 服务端改了本机位置之后：从它承认的那一点起，把后来走的路按现在的方块重走一遍；差得不多时镜头平滑跟上。
use crate::game::VoxelGame;
use glam::{DVec3, Vec2, Vec3};
use mw_player::collide::{supported, sweep};
use mw_player::movement::move_horizontal;
use mw_player::{Aabb, Camera, PlayerConfig, VoxelView, WorldView};

/// 差得比这远就直接切过去，格。
const SMOOTH: f32 = 1.5;
/// 镜头差距每过这么久缩到约三分之一，秒。
const FADE: f32 = 0.06;
/// 差距小到看不出来，格。
const CLOSE: f32 = 0.002;

/// 镜头还没跟上身体的那段差距。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Slip(Vec3);

impl Slip {
    /// 身体从镜头所在的 `from` 挪到了 `to`。
    fn moved(&mut self, from: Vec3, to: Vec3) {
        let gap = self.0 + (from - to);
        self.0 = if gap.length() <= SMOOTH {
            gap
        } else {
            Vec3::ZERO
        };
    }

    /// 过去了 `dt` 秒，给出这一帧要画的镜头。
    pub(crate) fn follow(&mut self, mut camera: Camera, dt: f32) -> Camera {
        self.0 *= (-dt.max(0.) / FADE).exp();
        if self.0.length() < CLOSE {
            self.0 = Vec3::ZERO;
        }
        camera.eye += self.0.as_dvec3();
        camera
    }
}

/// 按现在的方块走一步位移，碰到东西就停在那里或沿着它滑。
fn retry<V: VoxelView>(
    v: &V,
    cfg: &PlayerConfig,
    tall: f32,
    crouch: bool,
    mut pos: DVec3,
    by: Vec3,
) -> DVec3 {
    let body = |pos| Aabb::from_feet(pos, cfg.radius, tall);
    // 上升先抬再平移，下降先平移再落，和台阶、跳跃的真实路线一致。
    if by.y > 0. {
        pos.y += sweep(v, &body(pos), 1, f64::from(by.y));
    }
    let grounded = by.y <= 0. && supported(v, &body(pos), 0.05);
    let flat = Vec2::new(by.x, by.z);
    pos = move_horizontal(v, cfg, pos, tall, flat, crouch, grounded)
        .0
        .pos;
    if by.y < 0. {
        pos.y += sweep(v, &body(pos), 1, f64::from(by.y));
    }
    pos
}

impl VoxelGame {
    /// 从服务端承认的 `feet` 起重走 `after` 里的每一步位移，速度保留。返回每一步实际到达的脚底位置。
    ///
    /// `after` 为空或人在载具、大环上时停在 `feet`，返回空。
    pub fn replay_walk(&mut self, feet: [f32; 3], after: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let from = self.player.body.pos;
        let mut reached = Vec::new();
        if after.is_empty() || self.deck_pose().is_some() || self.driving().is_some() {
            self.correct_position(feet, None);
        } else {
            let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
            let tall = self.player.body.aabb(&self.player.cfg);
            let tall = (tall.max.y - tall.min.y) as f32;
            let crouch = self.player.body.crouching;
            let mut pos = Vec3::from_array(feet).as_dvec3();
            for &by in after {
                pos = retry(
                    &view,
                    &self.player.cfg,
                    tall,
                    crouch,
                    pos,
                    Vec3::from_array(by),
                );
                reached.push(pos.as_vec3().to_array());
            }
            self.player.shift(pos);
        }
        let to = self.player.body.pos;
        if let Some(life) = &mut self.remote_life {
            life.slip.moved(from.as_vec3(), to.as_vec3());
        }
        reached
    }
}

#[cfg(test)]
mod tests;
