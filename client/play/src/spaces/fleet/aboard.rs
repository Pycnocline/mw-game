//! 从驾驶位下到甲板上，以及人在甲板上怎么站。
use super::{over, Yard};
use crate::game::VoxelGame;
use crate::spaces::Stash;
use glam::{DQuat, DVec3, Quat, Vec3};
use mw_fleet::FrameSample;
use mw_motion::Pose;
use mw_player::{Carried, Look};
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::{leave_cabin_mover, Rider};
use mw_world::BlockPos;

/// 载具坐标的 -z 此刻朝哪，按玩家视角的算法。
pub(super) fn north(pose: &Pose) -> f32 {
    let [x, _, z] = pose.way_out([0.0, 0.0, -1.0]);
    (x as f32).atan2(-z as f32)
}

/// 车身歪过这么多，车上的人就改为站直，弧度。翻车时不会倒挂着。
const TIP: f64 = 1.0;

impl Yard {
    /// 站在这辆载具上的人，脚下地面的渲染朝向（画面用；物理采样请用 [`Self::cabin_sample`]）。
    pub(in crate::spaces) fn footing(&self, key: SpaceKey) -> Option<Quat> {
        let pose = self.fleet.shown(key)?;
        if pose.way_out([0.0, 1.0, 0.0])[1] < TIP.cos() {
            return Some(Quat::from_rotation_y(-north(&pose)));
        }
        Some(DQuat::from_array(pose.turn.0).normalize().as_quat())
    }

    /// 载具实际物理步的参考系样本，严禁使用渲染插值量 `shown`。
    pub(in crate::spaces) fn cabin_sample(&self, key: SpaceKey) -> Option<FrameSample> {
        self.fleet.frame_sample(key)
    }
}

impl crate::spaces::SpaceHost {
    /// 推进大环或直格舱内未固定玩家的物理步（120 Hz 固定子步）。
    pub(in crate::spaces) fn step_attached_physics(
        &mut self,
        player: &mut mw_player::Player,
        registry: &mw_world::Registry,
        movement: &mw_player::MoveInput,
        step: (SpaceKey, bool, u64, f32),
        mag_boots: mw_space_walk::SurfaceConstraint,
    ) {
        let (key, is_ring, now_ms, dt) = step;
        let mut rider = std::mem::take(&mut self.rider);
        let nearby_step = self.nearby(now_ms);
        if let Some(near) = nearby_step.iter().find(|x| x.key == key) {
            if is_ring {
                let now = mw_motion::Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
                let ext_g = self.ring_external_gravity(key, f64::from(player.cfg.gravity));
                rider.set_external_gravity(ext_g);
                let constraint = if self.owners.contains_key(&key) {
                    Some(mag_boots)
                } else {
                    rider.constraint()
                };
                let shape = self
                    .spaces
                    .get(key)
                    .map_or_else(mw_ring::RingShape::standard, mw_space_walk::ring_shape_of);
                let sample = self
                    .rings
                    .get(&key)
                    .and_then(|ring| ring.frame_sample_for(shape, now, ext_g))
                    .map_or_else(|| near.frame_sample(now_ms, ext_g, [0.0; 3]), |(_, s)| s);
                rider.step_ring_physics_with(
                    player, near, &sample, movement, constraint, registry, dt,
                );
            } else if let Some(sample) = self.yard.as_ref().and_then(|y| y.cabin_sample(key)) {
                rider.step_cabin_physics(player, near, &sample, movement, registry, dt);
            }
        }
        self.rider = rider;
    }
}

impl VoxelGame {
    /// 读取指定载具的实际物理步参考系样本（严禁使用渲染插值量 `shown`）。
    #[must_use]
    pub fn vehicle_frame_sample(&self, key: SpaceKey) -> Option<FrameSample> {
        self.dim.spaces.yard.as_ref()?.cabin_sample(key)
    }

    /// 站到载具的一格上，离格底 `up`。使用真实物理姿态并通过单次 `surface_velocity` 换算外层速度。
    pub(super) fn stand_aboard(&mut self, key: SpaceKey, pose: Pose, cell: BlockPos, up: f32) {
        let pose = self
            .dim
            .spaces
            .yard
            .as_ref()
            .and_then(|y| y.fleet.pose(key))
            .unwrap_or(pose);
        let placed = Placed {
            grid: Grid::Straight,
            pose,
        };
        let pos = DVec3::new(
            f64::from(cell.x) + 0.5,
            f64::from(cell.y as f32 + up),
            f64::from(cell.z) + 0.5,
        );
        let outer = leave_cabin_mover(&placed, pos.to_array(), [0.0; 3]);
        let outer_pos = over(&pose, cell, f64::from(up));
        let outer_vel = Vec3::from(outer.velocity.map(|v| v as f32));
        self.player.teleport(outer_pos);
        let look = self.player.look;
        let turned = Look {
            yaw: (look.yaw - north(&pose)).rem_euclid(std::f32::consts::TAU),
            ..look
        };
        let outer_carried = Carried {
            pos: self.player.body.pos,
            previous: self.player.body.pos,
            vel: outer_vel,
            look,
        };
        self.player.carry(outer_carried);
        let inner = Carried {
            pos,
            previous: pos,
            vel: Vec3::ZERO,
            look: turned,
        };
        self.dim.spaces.rider = Rider::inside(key, placed);
        self.dim.spaces.stash = Some(Stash {
            inner,
            shown: Some(outer_carried),
            on_ground: self.player.body.on_ground,
            crouching: self.player.body.crouching,
        });
    }
}
