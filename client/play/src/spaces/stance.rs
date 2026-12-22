//! 第三人称要用的：自己的身体在附着空间里怎么站，镜头往后退时会不会撞上空间里的方块。
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{Quat, Vec3};
use mw_player::VoxelView;
use mw_space_store::SpaceKey;

/// 往后退时每隔多远查一格。
const STEP: f32 = 0.1;
/// 镜头离方块至少留多远，与主世界的一致。
const MARGIN: f32 = 0.25;

/// 自己的身体在主世界里怎么摆。
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    /// 脚底，主世界坐标。
    pub feet: Vec3,
    /// 脚下地面的朝向。
    pub turn: Quat,
    /// 在那块地面上的水平角。
    pub yaw: f32,
    /// 俯仰角。
    pub pitch: f32,
    /// 在那块地面上走多快，格每秒。环或车带着人走不算，腾空和坐着时是 0。
    pub pace: f32,
}

impl VoxelGame {
    /// 没有附着空间可言时忘掉站姿。
    pub(super) fn forget_stance(&mut self) {
        let host = &mut self.dim.spaces;
        (host.footing, host.stance) = Default::default();
    }

    /// 每帧走完路、换回主世界坐标之前调用：玩家坐标还是脚下格子的。
    pub(super) fn note_stance(&mut self, dt: f32) {
        let player = &self.player;
        // 用镜头同一份插值，走动时人和镜头不会错开。
        let feet = player.camera().eye - Vec3::Y * player.body.eye_height;
        let look = player.look;
        let world = (feet, Quat::IDENTITY, look.yaw, look.pitch);
        let aboard = |key: u32, at: Vec3, yaw, pitch| {
            let feet = self.deck_point(key, at.into())?;
            Some((feet, self.deck_tilt(key, at.into())?, yaw, pitch))
        };
        let on = match self.driving().and_then(|_| self.deck_pose()) {
            Some(seat) => aboard(seat.space, seat.feet.into(), seat.yaw, seat.pitch),
            None => {
                let current = self.dim.spaces.rider.current();
                current.and_then(|key| aboard(key.0, feet, look.yaw, look.pitch))
            }
        };
        let (feet, ground, yaw, pitch) = on.unwrap_or(world);
        let pace = self.pace();
        let host = &mut self.dim.spaces;
        let (turn, yaw) = host.footing.follow(ground, yaw, dt);
        host.stance = Some(Stance {
            feet,
            turn,
            yaw,
            pitch,
            pace,
        });
    }

    /// 玩家坐标里的水平速度。
    fn pace(&self) -> f32 {
        let body = &self.player.body;
        let seated = self.driving().is_some() || self.riding().is_some();
        if seated || !body.on_ground {
            return 0.0;
        }
        body.vel.x.hypot(body.vel.z)
    }

    /// 自己的身体此刻怎么摆，主世界坐标。
    pub fn stance(&self) -> Stance {
        let player = &self.player;
        self.dim.spaces.stance.unwrap_or_else(|| Stance {
            feet: player.camera().eye - Vec3::Y * player.body.eye_height,
            turn: Quat::IDENTITY,
            yaw: player.look.yaw,
            pitch: player.look.pitch,
            pace: self.pace(),
        })
    }

    /// 镜头从 `eye` 退到 `to`，被大环或载具的方块挡住就停在前面。自己开着的那辆不算。
    pub(crate) fn camera_clear(&self, eye: Vec3, to: Vec3) -> Vec3 {
        self.dim
            .spaces
            .clear(&self.registry, self.driving(), eye, to)
    }
}

impl SpaceHost {
    fn clear(
        &self,
        registry: &mw_world::Registry,
        skip: Option<SpaceKey>,
        eye: Vec3,
        to: Vec3,
    ) -> Vec3 {
        let way = to - eye;
        let far = way.length();
        if self.quiet() || far < STEP {
            return to;
        }
        let way = way / far;
        let mut free = far;
        for near in self.nearby(self.now_ms) {
            if Some(near.key) == skip {
                continue;
            }
            let view = near.view(registry);
            let blocked = |d: f32| {
                let at = (eye + way * d).as_dvec3().to_array();
                let at = Vec3::from(near.placed.point_in(at).map(|v| v as f32));
                let cell = at.floor();
                at.y - cell.y < view.solid_height(cell.as_ivec3())
                    && view.medium(cell.as_ivec3()) == mw_player::Medium::Solid
            };
            let steps = ((free + MARGIN) / STEP).ceil() as u32;
            if let Some(i) = (1..=steps).find(|&i| blocked(i as f32 * STEP)) {
                free = free.min((i as f32 * STEP - MARGIN).max(0.0));
            }
        }
        eye + way * free
    }
}
