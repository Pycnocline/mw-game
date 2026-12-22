//! 从驾驶位下到甲板上，以及人在甲板上怎么站。
use super::{over, Yard};
use crate::game::VoxelGame;
use crate::spaces::Stash;
use glam::{DQuat, Quat, Vec3};
use mw_motion::Pose;
use mw_player::{Carried, Look};
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::Rider;
use mw_world::BlockPos;

/// 载具坐标的 -z 此刻朝哪，按玩家视角的算法。
pub(super) fn north(pose: &Pose) -> f32 {
    let [x, _, z] = pose.way_out([0.0, 0.0, -1.0]);
    (x as f32).atan2(-z as f32)
}

/// 车身歪过这么多，车上的人就改为站直，弧度。翻车时不会倒挂着。
const TIP: f64 = 1.0;

impl Yard {
    /// 站在这辆载具上的人，脚下地面的朝向。
    pub(in crate::spaces) fn footing(&self, key: SpaceKey) -> Option<Quat> {
        let pose = self.fleet.shown(key)?;
        if pose.way_out([0.0, 1.0, 0.0])[1] < TIP.cos() {
            return Some(Quat::from_rotation_y(-north(&pose)));
        }
        Some(DQuat::from_array(pose.turn.0).normalize().as_quat())
    }
}

impl VoxelGame {
    /// 站到载具的一格上，离格底 `up`。直接算在车上，车还在开也不会被甩在后面。
    pub(super) fn stand_aboard(&mut self, key: SpaceKey, pose: Pose, cell: BlockPos, up: f32) {
        self.player.teleport(over(&pose, cell, f64::from(up)));
        let at = |pos: Vec3, look: Look| Carried {
            pos,
            previous: pos,
            vel: Vec3::ZERO,
            look,
        };
        let look = self.player.look;
        let turned = Look {
            yaw: (look.yaw - north(&pose)).rem_euclid(std::f32::consts::TAU),
            ..look
        };
        let pos = Vec3::new(cell.x as f32 + 0.5, cell.y as f32 + up, cell.z as f32 + 0.5);
        let placed = Placed {
            grid: Grid::Straight,
            pose,
        };
        self.dim.spaces.rider = Rider::inside(key, placed);
        self.dim.spaces.stash = Some(Stash {
            inner: at(pos, turned),
            shown: Some(at(self.player.body.pos, look)),
        });
    }
}
