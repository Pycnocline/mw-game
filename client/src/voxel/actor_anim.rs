//! 生物的动作：按画面上实际挪了多远算迈步，站住了收腿、呼吸、转头看人。
//!
//! 只管画面。输入是每帧的插值实例和过去的秒数，单机、联机走同一条路；
//! 不写台账、不进存档，也不影响点选和判定。

use crate::voxel::actors::ActorRenderInstance;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// 每走一格腿摆过的相位，弧度。
const STRIDE: f32 = 5.0;
/// 走满步幅的速度，格每秒。
const FULL_STRIDE_SPEED: f32 = 1.5;
/// 腿的最大摆角，弧度。
const LEG_SWING: f32 = 0.65;
/// 一帧挪得比这还远就是瞬移，不迈步。
const JUMP: f32 = 1.5;
/// 多近的观察者会让生物扭头看过来，格。
const LOOK_RANGE: f32 = 8.0;
/// 头相对身子最多扭多少，弧度。
const HEAD_TURN: f32 = 1.2;
/// 头最多抬低多少，弧度。
const HEAD_TILT: f32 = 0.6;

/// 一只生物这一帧的姿势；默认是直立站好。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorAnim {
    /// 迈步：腿绕胯的摆角，两条腿一正一负。
    pub leg: f32,
    /// 手臂在本来姿势上的附加摆角，左手取正右手取负。
    pub arm: f32,
    /// 头相对身子的左右扭角。
    pub head_yaw: f32,
    /// 头的俯仰，负值抬头。
    pub head_pitch: f32,
    /// 身子朝向，比台账的朝向转得平滑。
    pub yaw: Option<f32>,
    /// 这只生物自己的钟，秒；摇尾、浮件按它走。
    pub clock: f32,
}

#[derive(Clone, Copy)]
struct State {
    pos: [f32; 3],
    yaw: f32,
    speed: f32,
    phase: f32,
    head: [f32; 2],
}

/// 记着每只生物上一帧在哪、步子迈到哪。
#[derive(Default)]
pub struct Animator {
    states: BTreeMap<u64, State>,
    seconds: f32,
}

/// `to - from` 归到 `[-PI, PI)`。
fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// 离目标靠近一步；`tau` 越小跟得越紧。
fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

/// 观察者在近处且不在背后时，头该扭到的角度。
fn look_at(a: &ActorRenderInstance, yaw: f32, viewer: [f32; 3]) -> Option<[f32; 2]> {
    let d = [
        viewer[0] - a.pos[0],
        viewer[1] - (a.pos[1] + a.height * 0.85),
        viewer[2] - a.pos[2],
    ];
    let flat = d[0].hypot(d[2]);
    let side = turn(yaw, d[0].atan2(d[2]));
    (flat < LOOK_RANGE && flat > 0.2 && side.abs() < HEAD_TURN + 0.4).then(|| {
        [
            side.clamp(-HEAD_TURN, HEAD_TURN),
            (-d[1].atan2(flat)).clamp(-HEAD_TILT, HEAD_TILT),
        ]
    })
}

impl Animator {
    /// 过了 `dt` 秒后各实例的姿势，顺序与 `actors` 相同。`viewer` 是本机玩家的眼睛。
    /// 不在 `actors` 里的生物随即忘掉。
    pub fn update(
        &mut self,
        dt: f32,
        actors: &[ActorRenderInstance],
        viewer: Option<[f32; 3]>,
    ) -> Vec<ActorAnim> {
        let dt = dt.clamp(0.0, 0.25);
        self.seconds += dt;
        let mut next = BTreeMap::new();
        let out = actors
            .iter()
            .map(|a| {
                let mut s = self.states.get(&a.id).copied().unwrap_or(State {
                    pos: a.pos,
                    yaw: a.yaw,
                    speed: 0.0,
                    phase: 0.0,
                    head: [0.0; 2],
                });
                let moved = (a.pos[0] - s.pos[0]).hypot(a.pos[2] - s.pos[2]);
                let moved = if moved > JUMP { 0.0 } else { moved };
                if dt > 0.0 {
                    s.speed += (moved / dt - s.speed) * ease(dt, 0.12);
                }
                s.phase = (s.phase + moved * STRIDE).rem_euclid(TAU);
                s.pos = a.pos;
                s.yaw += turn(s.yaw, a.yaw) * ease(dt, 0.08);
                // 每只错开，站成一排时不会齐刷刷地动。
                let own = self.seconds + (a.id % 97) as f32 * 0.71;
                let glance = [(own * 0.45).sin().powi(3) * 0.7, 0.0];
                let head = viewer.and_then(|v| look_at(a, s.yaw, v)).unwrap_or(glance);
                for (now, want) in s.head.iter_mut().zip(head) {
                    *now += (want - *now) * ease(dt, 0.15);
                }
                next.insert(a.id, s);
                let stride = (s.speed / FULL_STRIDE_SPEED).min(1.0);
                let walk = s.phase.sin() * LEG_SWING * stride;
                let breathe = (own * 1.8).sin() * 0.05 * (1.0 - stride);
                ActorAnim {
                    leg: walk,
                    arm: walk * 0.35 + breathe,
                    head_yaw: s.head[0],
                    head_pitch: s.head[1],
                    yaw: Some(s.yaw),
                    clock: own,
                }
            })
            .collect();
        self.states = next;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> ActorRenderInstance {
        ActorRenderInstance {
            id: 1,
            kind_name: "base:mob_wanderer".into(),
            pos: [x, 0.0, 0.0],
            yaw: 0.0,
            half_width: 0.35,
            height: 1.8,
        }
    }

    #[test]
    fn legs_swing_while_moving_and_come_together_when_standing() {
        let mut anim = Animator::default();
        let mut widest = 0.0_f32;
        for n in 0..120 {
            let pose = anim.update(1.0 / 60.0, &[at(n as f32 * 0.025)], None)[0];
            widest = widest.max(pose.leg.abs());
        }
        assert!(widest > 0.5, "走动时迈步，最大 {widest}");
        let mut last = ActorAnim::default();
        for _ in 0..90 {
            last = anim.update(1.0 / 60.0, &[at(119.0 * 0.025)], None)[0];
        }
        assert!(last.leg.abs() < 0.01, "站住后收腿：{}", last.leg);
    }

    #[test]
    fn the_head_follows_a_nearby_viewer_only() {
        let mut anim = Animator::default();
        let mut pose = ActorAnim::default();
        for _ in 0..90 {
            pose = anim.update(1.0 / 60.0, &[at(0.0)], Some([3.0, 1.5, 3.0]))[0];
        }
        assert!((pose.head_yaw - PI / 4.0).abs() < 0.05);
        for _ in 0..90 {
            pose = anim.update(1.0 / 60.0, &[at(0.0)], Some([40.0, 1.5, 40.0]))[0];
        }
        assert!(pose.head_yaw.abs() < 0.75);
        assert!(anim.update(0.0, &[], None).is_empty());
    }
}
