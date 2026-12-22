//! 船在服务端就是一个常驻生物个体；乘坐关系只在内存里。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_runtime::{ActorDelta, ActorPose, ActorSpec, Residency};
use mw_transport::{
    heading_from_motion, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM, BOAT_KIND, BOAT_SEAT_UP,
};

pub(super) const BOAT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: BOAT_HALF_WIDTH_MM,
    height_mm: BOAT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 一次位姿上报里船最多跟着走多远（格），超出视为被传送走了。
const MAX_HOP: f32 = 4.0;

impl Wildlife {
    /// 活动中的船的位姿。
    pub(in crate::authority) fn boat_pose(&self, id: u64) -> Option<ActorPose> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .find(|r| r.id == id && names.name(r.kind) == Some(BOAT_KIND))
            .map(|r| r.pose)
    }

    pub(in crate::authority) fn spawn_boat(
        &mut self,
        pos_mm: [i32; 3],
        yaw_mdeg: i32,
    ) -> Option<u64> {
        let op = ActorOp::SpawnWith {
            kind: BOAT_KIND.to_owned(),
            pos_mm,
            residency: Residency::Persistent,
        };
        let id = self.run_actor_op(op).into_iter().find_map(|d| match d {
            ActorDelta::Spawned(rec) => Some(rec.id),
            _ => None,
        })?;
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
        let pose = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg,
        };
        self.run_actor_op(ActorOp::SetPose { id, pose });
        Some(id)
    }

    /// 坐着这条船的玩家。
    pub(in crate::authority) fn riders_of(&self, boat: u64) -> Vec<u64> {
        self.riders
            .iter()
            .filter_map(|(&p, &b)| (b == boat).then_some(p))
            .collect()
    }

    pub(in crate::authority) fn set_rider(&mut self, player: u64, boat: Option<u64>) {
        match boat {
            Some(b) => self.riders.insert(player, b),
            None => self.riders.remove(&player),
        };
    }

    /// 乘坐者的位姿通过校验后把船挪过去。`water` 判断某个船底位置是否浮在水上：
    /// 上岸只能蹭很小的步子，这样下船瞬间的位姿不会把船拖到岸上。
    pub(in crate::authority) fn follow_rider(
        &mut self,
        player: u64,
        feet: [f32; 3],
        water: impl Fn([f32; 3]) -> bool,
    ) {
        let Some(&id) = self.riders.get(&player) else {
            return;
        };
        let Some(old) = self.boat_pose(id) else {
            self.riders.remove(&player);
            return;
        };
        let to = [feet[0], feet[1] - BOAT_SEAT_UP, feet[2]];
        let [dx, dy, dz]: [f32; 3] = std::array::from_fn(|i| to[i] - old.pos_mm[i] as f32 / 1000.0);
        let hop = dx.hypot(dz);
        if hop > MAX_HOP || dy.abs() > MAX_HOP || (hop > 0.2 && !water(to)) {
            return;
        }
        let pose = ActorPose {
            pos_mm: to.map(|v| (v * 1000.0).round() as i32),
            vel_mm_s: [0; 3],
            yaw_mdeg: heading_from_motion(old.yaw_mdeg, dx, dz),
        };
        if pose != old {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
