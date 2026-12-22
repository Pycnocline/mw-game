//! 船、矿车与坐骑在服务端就是常驻生物个体；乘坐关系只在内存里。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_runtime::{ActorDelta, ActorPose, ActorSpec, Residency};
use mw_transport::{
    heading_from_motion, item_of, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM, BOAT_SEAT_UP,
    CART_HALF_WIDTH_MM, CART_HEIGHT_MM, CART_KIND, CART_SEAT_UP, MOUNT_HALF_WIDTH_MM,
    MOUNT_HEIGHT_MM, MOUNT_KIND, MOUNT_SEAT_UP,
};

pub(super) const BOAT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: BOAT_HALF_WIDTH_MM,
    height_mm: BOAT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

pub(super) const CART_SPEC: ActorSpec = ActorSpec {
    half_width_mm: CART_HALF_WIDTH_MM,
    height_mm: CART_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

pub(super) const MOUNT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: MOUNT_HALF_WIDTH_MM,
    height_mm: MOUNT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 骑手一次挪出这么远就是下鞍了，坐骑留在原地。
const MOUNT_HOP: f32 = 1.0;

/// 一次位姿上报里载具最多跟着走多远（格），超出视为被传送走了。
const MAX_HOP: f32 = 4.0;

impl Wildlife {
    /// 活动中的载具：种类名与位姿。
    pub(in crate::authority) fn vehicle(&self, id: u64) -> Option<(String, ActorPose)> {
        let names = self.actors.names();
        let rec = self.actors.book().active().find(|r| r.id == id)?;
        let kind = names.name(rec.kind)?;
        item_of(kind)?;
        Some((kind.to_owned(), rec.pose))
    }

    pub(in crate::authority) fn spawn_vehicle(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        yaw_mdeg: i32,
    ) -> Option<u64> {
        let op = ActorOp::SpawnWith {
            kind: kind.to_owned(),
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

    /// 坐着这辆载具的玩家。
    pub(in crate::authority) fn riders_of(&self, id: u64) -> Vec<u64> {
        self.riders
            .iter()
            .filter_map(|(&p, &b)| (b == id).then_some(p))
            .collect()
    }

    pub(in crate::authority) fn set_rider(&mut self, player: u64, id: Option<u64>) {
        match id {
            Some(b) => self.riders.insert(player, b),
            None => self.riders.remove(&player),
        };
    }

    /// 乘坐者的位姿通过校验后把载具挪过去。`water` 与 `rail` 判断某个车底位置是否浮在水上、
    /// 在铁轨上：船上岸只能蹭很小的步子，矿车离了铁轨不动，这样下车瞬间的位姿不会把它拖走。
    pub(in crate::authority) fn follow_rider(
        &mut self,
        player: u64,
        feet: [f32; 3],
        water: impl Fn([f32; 3]) -> bool,
        rail: impl Fn([f32; 3]) -> bool,
    ) {
        let Some(&id) = self.riders.get(&player) else {
            return;
        };
        let Some((kind, old)) = self.vehicle(id) else {
            self.riders.remove(&player);
            return;
        };
        let seat = match kind.as_str() {
            CART_KIND => CART_SEAT_UP,
            MOUNT_KIND => MOUNT_SEAT_UP,
            _ => BOAT_SEAT_UP,
        };
        let to = [feet[0], feet[1] - seat, feet[2]];
        let [dx, dy, dz]: [f32; 3] = std::array::from_fn(|i| to[i] - old.pos_mm[i] as f32 / 1000.0);
        let hop = dx.hypot(dz);
        let held = match kind.as_str() {
            CART_KIND => rail(to),
            MOUNT_KIND => hop <= MOUNT_HOP,
            _ => hop <= 0.2 || water(to),
        };
        if hop > MAX_HOP || dy.abs() > MAX_HOP || !held {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::wildlife::WildlifeLimits;
    use mw_runtime::MemoryStore;
    use std::collections::BTreeSet;

    #[test]
    fn a_mount_follows_small_steps_and_stays_put_on_a_dismount_hop() {
        let mut w = Wildlife::open(
            &mut MemoryStore::default(),
            42,
            0,
            &BTreeSet::new(),
            WildlifeLimits::default(),
        )
        .unwrap();
        let id = w.spawn_vehicle(MOUNT_KIND, [500, 1_000, 500], 0).unwrap();
        w.set_rider(1, Some(id));
        let feet = |x: f32| [x, 1.0 + MOUNT_SEAT_UP, 0.5];
        w.follow_rider(1, feet(1.0), |_| false, |_| false);
        assert_eq!(w.vehicle(id).unwrap().1.pos_mm, [1_000, 1_000, 500]);
        // 下鞍时玩家一下挪到旁边，坐骑不跟过去。
        w.follow_rider(1, feet(2.6), |_| false, |_| false);
        assert_eq!(w.vehicle(id).unwrap().1.pos_mm, [1_000, 1_000, 500]);
    }
}
