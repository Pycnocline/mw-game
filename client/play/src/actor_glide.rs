//! 玩法包按固定步长挪动生物，画面比步长密：在两步之间补出中间位置，只管画和点选，不改台账。

use mw_runtime::ActorPose;
use std::collections::BTreeMap;

/// 玩法包挪动生物的步长，毫秒。
pub(crate) const STEP_MS: u64 = 50;
/// 一步挪得比这还远（毫米）就是瞬移，直接出现在新位置。
const JUMP_MM: u32 = 1_500;
const TURN: i64 = 360_000;

/// 正在补间的生物：从哪个位姿出发，哪一刻（毫秒）出发。
#[derive(Default)]
pub(crate) struct Glides(BTreeMap<u64, (ActorPose, u64)>);

impl Glides {
    /// 生物 `id` 在 `now_ms` 之前最近的步界上从 `from` 挪到了 `to`。
    pub(crate) fn start(&mut self, id: u64, from: ActorPose, to: ActorPose, now_ms: u64) {
        let far = |i: usize| from.pos_mm[i].abs_diff(to.pos_mm[i]) > JUMP_MM;
        if (0..3).any(far) {
            self.0.remove(&id);
        } else {
            self.0.insert(id, (from, now_ms / STEP_MS * STEP_MS));
        }
    }

    /// 去掉已经走完的。
    pub(crate) fn settle(&mut self, now_ms: u64) {
        self.0
            .retain(|_, (_, at)| now_ms < at.saturating_add(STEP_MS));
    }

    /// 台账里是 `pose`，此刻该画在哪。
    pub(crate) fn shown(&self, id: u64, pose: ActorPose, now_ms: u64) -> ActorPose {
        let Some(&(from, at)) = self.0.get(&id) else {
            return pose;
        };
        let (part, whole) = (now_ms.saturating_sub(at) as i64, STEP_MS as i64);
        if part >= whole {
            return pose;
        }
        let between = |a: i32, by: i64| a + (by * part / whole) as i32;
        let turn = i64::from(pose.yaw_mdeg) - i64::from(from.yaw_mdeg);
        // 朝近的那边转。
        let turn = (turn + TURN / 2).rem_euclid(TURN) - TURN / 2;
        ActorPose {
            pos_mm: std::array::from_fn(|i| {
                let by = i64::from(pose.pos_mm[i]) - i64::from(from.pos_mm[i]);
                between(from.pos_mm[i], by)
            }),
            yaw_mdeg: between(from.yaw_mdeg, turn).rem_euclid(TURN as i32),
            ..pose
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, yaw: i32) -> ActorPose {
        ActorPose {
            pos_mm: [x, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: yaw,
        }
    }

    #[test]
    fn a_step_is_spread_over_the_time_until_the_next_one() {
        let mut g = Glides::default();
        // 帧落在步界之后 6 毫秒，补间仍从步界算起，下一步接得上。
        g.start(1, at(0, 350_000), at(110, 10_000), 106);
        let shown = |g: &Glides, now| {
            let p = g.shown(1, at(110, 10_000), now);
            (p.pos_mm[0], p.yaw_mdeg)
        };
        assert_eq!(shown(&g, 100), (0, 350_000));
        assert_eq!(shown(&g, 125), (55, 0));
        assert_eq!(shown(&g, 150), (110, 10_000));
        g.settle(149);
        assert_eq!(g.0.len(), 1);
        g.settle(150);
        assert!(g.0.is_empty());
    }

    #[test]
    fn a_teleport_is_not_smeared() {
        let mut g = Glides::default();
        g.start(1, at(0, 0), at(3_000, 0), 100);
        assert_eq!(g.shown(1, at(3_000, 0), 101).pos_mm[0], 3_000);
    }
}
