//! 本机走过、服务端还没确认的路。
//!
//! 主线程每帧交来位置，这里按编号和时刻记成一串步子；后台把没确认的整段反复上报，丢一帧也不缺。
//! 服务端改了位置时，从它承认的那一点起，把之后走的位移交回主线程重走一遍，人不必退回去站住。
use crate::PlayerPose;
use mw_network::authority::{
    FrameStamp, MotionMode, MotionState, MoveMeta, PathStep, PlayerMove, PlayerPath,
    MAX_PATH_STEPS, MAX_REL_SPEED, MAX_STEP_AGE_MS,
};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 走动时至少隔多久记一步。
const STEP: Duration = Duration::from_millis(15);
/// 只转头时至少隔多久记一步。
const TURN: Duration = Duration::from_millis(60);
/// 重走之后这么久以内又被改，说明本机看到的地形不对，这次直接停在服务端说的位置。
const AGAIN: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    sequence: u64,
    at: Instant,
    pub(crate) pose: PlayerPose,
    pub(crate) motion: Option<MotionState>,
}

/// 服务端改了本机的位置。
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    /// 服务端承认的位姿。
    pub pose: PlayerPose,
    /// 在那之后本机又走的每一步位移，由旧到新。为空就停在 `pose`。
    pub after: Vec<[f32; 3]>,
}

/// 交给后台上报的一份。
#[derive(Clone, Debug, Default)]
pub(crate) struct Unconfirmed {
    /// 第几次入场。与后台的对不上时不上报。
    pub(crate) serial: u64,
    turn: u32,
    unsettled: bool,
    /// 为空表示暂停上报。
    pub(crate) steps: Arc<[Step]>,
}

impl Unconfirmed {
    /// 组成要发的一帧。
    pub(crate) fn path(&self, lease: u64) -> PlayerPath {
        let steps = self.steps.iter().map(|s| PathStep {
            sequence: s.sequence,
            age_ms: (s.at.elapsed().as_millis()).min(MAX_STEP_AGE_MS.into()) as u32,
            pose: s.pose,
        });
        PlayerPath {
            lease,
            turn: self.turn,
            unsettled: self.unsettled,
            steps: steps.collect(),
        }
    }

    /// 若当前仅有单步且无未决挖放，可构造点位上报用于 `update_presence_ext`。
    pub(crate) fn single_move(&self, lease: u64) -> Option<PlayerMove> {
        if self.steps.len() != 1 || self.unsettled {
            return None;
        }
        let s = self.steps[0];
        Some(PlayerMove {
            lease,
            sequence: s.sequence,
            pose: Some(s.pose),
        })
    }

    /// 构造本次上报携带的版本化 [`MoveMeta`]（优先用显式运动状态，否则按相邻步推导）。
    pub(crate) fn move_meta(&self, stamp: &FrameStamp) -> MoveMeta {
        let space = self
            .steps
            .last()
            .and_then(|s| s.pose.aboard.map(|a| a.space));
        let motion = self
            .steps
            .last()
            .and_then(|s| s.motion)
            .unwrap_or_else(|| infer_step_motion(&self.steps));
        MoveMeta {
            stamp: FrameStamp::new(stamp.dim.as_str(), space, stamp.time_ms, stamp.version),
            motion,
        }
    }

    #[cfg(test)]
    pub(crate) fn standing(serial: u64, pose: PlayerPose) -> Self {
        let mut trail = Trail::default();
        trail.record(pose, Instant::now());
        trail.unconfirmed(serial, false)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Trail {
    /// 第一步是最后确认的那一步，还没确认过就是第一个没确认的。
    steps: VecDeque<Step>,
    last: u64,
    settled: u64,
    turn: u32,
    /// 入场以后服务端还没确认过任何一步。
    fresh: bool,
    pulled: Option<Instant>,
    /// 刚交回主线程重走的那些步子的时刻。
    redo: Vec<Instant>,
}

impl Trail {
    /// 入场或暂停：之前的路不再有意义。编号接着用，服务端靠它去重。
    pub(crate) fn clear(&mut self) {
        self.steps.clear();
        self.redo.clear();
        self.fresh = true;
    }

    /// 记下此刻的位置，太密的跳过。返回有没有新的一步。
    #[cfg(test)]
    pub(crate) fn record(&mut self, pose: PlayerPose, now: Instant) -> bool {
        self.record_with_motion(pose, None, now)
    }

    /// 记下此刻的位置与可选运动状态；`motion` 为空时由相邻步位移与耗时自动推导。
    pub(crate) fn record_with_motion(
        &mut self,
        pose: PlayerPose,
        motion: Option<MotionState>,
        now: Instant,
    ) -> bool {
        self.redo.clear();
        if let Some(last) = self.steps.back() {
            let still = last.pose.feet == pose.feet && last.pose.aboard == pose.aboard;
            let gap = if still { TURN } else { STEP };
            let hop = pose.lift.is_some() && last.pose.lift.is_none();
            let toggle = pose.crouching != last.pose.crouching;
            let mode_changed = motion.map(|m| m.mode) != last.motion.map(|m| m.mode);
            if (last.pose == pose && !mode_changed)
                || (now.duration_since(last.at) < gap && !hop && !toggle && !mode_changed)
            {
                return false;
            }
        }
        self.push(pose, motion, now);
        true
    }

    fn push(&mut self, pose: PlayerPose, motion: Option<MotionState>, at: Instant) {
        if self.steps.len() >= MAX_PATH_STEPS {
            self.thin();
        }
        self.last += 1;
        self.steps.push_back(Step {
            sequence: self.last,
            at,
            pose,
            motion,
        });
    }

    /// 断得太久、步子装不下时，去掉最不影响路线的一步。
    fn thin(&mut self) {
        let bend = |i: usize| {
            let [a, b, c] = [i - 1, i, i + 1].map(|k| &self.steps[k]);
            if b.pose.lift.is_some() || a.pose.aboard.is_some() || c.pose.aboard.is_some() {
                return f32::MAX;
            }
            let whole = (c.at - a.at).as_secs_f32().max(f32::EPSILON);
            let part = (b.at - a.at).as_secs_f32() / whole;
            (0..3)
                .map(|k| {
                    let straight = a.pose.feet[k] + (c.pose.feet[k] - a.pose.feet[k]) * part;
                    (b.pose.feet[k] - straight).abs()
                })
                .fold(0., f32::max)
        };
        let least = (1..self.steps.len() - 1).min_by(|&a, &b| bend(a).total_cmp(&bend(b)));
        if let Some(i) = least {
            self.steps.remove(i);
        }
    }

    /// 服务端的回复：确认到 `settled`，校正到第 `turn` 次，承认的位姿是 `pose`。
    pub(crate) fn hear(
        &mut self,
        (settled, turn): (u64, u32),
        pose: PlayerPose,
        now: Instant,
    ) -> Option<Correction> {
        if turn < self.turn {
            return None;
        }
        if self.steps.is_empty() {
            // 正在等脚下的方块，没有路要改；之后从新位置走起，直接用新的校正号。
            self.turn = turn;
            return None;
        }
        if turn == self.turn {
            if settled >= self.steps[0].sequence {
                self.fresh = false;
                self.settled = self.settled.max(settled);
                while self.steps.get(1).is_some_and(|s| s.sequence <= settled) {
                    self.steps.pop_front();
                }
            }
            return None;
        }
        self.turn = turn;
        // 传送后按入场处理：路本来就是从新位置走起的，只要换上新的校正号。
        if self.fresh && self.steps[0].pose.feet == pose.feet {
            return None;
        }
        self.fresh = false;
        let from = self.steps.iter().position(|s| {
            s.sequence == settled
                && s.pose.feet == pose.feet
                && self.steps.iter().all(|s| s.pose.aboard.is_none())
        });
        let again = self.pulled.is_some_and(|t| now.duration_since(t) < AGAIN);
        self.pulled = Some(now);
        let old: Vec<Step> = match from.filter(|_| !again) {
            Some(i) => self.steps.drain(i..).collect(),
            None => Vec::new(),
        };
        self.steps.clear();
        self.push(pose, None, old.first().map_or(now, |s| s.at));
        self.redo = old.iter().skip(1).map(|s| s.at).collect();
        let after = old.windows(2).map(|w| {
            let [a, b] = [w[0].pose.feet, w[1].pose.feet];
            std::array::from_fn(|k| b[k] - a[k])
        });
        Some(Correction {
            pose,
            after: after.collect(),
        })
    }

    /// 主线程把 [`Correction::after`] 重走了一遍，`feet` 是每一步实际到达的位置。
    pub(crate) fn retrace(&mut self, feet: &[[f32; 3]]) {
        let Some(mut pose) = self.steps.back().map(|s| s.pose) else {
            return;
        };
        for (&feet, at) in feet.iter().zip(std::mem::take(&mut self.redo)) {
            pose.feet = feet;
            self.push(pose, None, at);
        }
    }

    /// 还没确认的那一段；都确认了就只有脚下这一步，用来续租约和看别人。
    pub(crate) fn unconfirmed(&self, serial: u64, unsettled: bool) -> Unconfirmed {
        let done = (self.steps.iter()).take_while(|s| s.sequence <= self.settled);
        let skip = done.count().min(self.steps.len().saturating_sub(1));
        Unconfirmed {
            serial,
            turn: self.turn,
            unsettled,
            steps: self.steps.iter().skip(skip).copied().collect(),
        }
    }
}

fn infer_step_motion(steps: &[Step]) -> MotionState {
    if steps.len() < 2 {
        return MotionState::default();
    }
    let (prev, last) = (&steps[steps.len() - 2], &steps[steps.len() - 1]);
    let same_space = prev.pose.aboard.map(|a| a.space) == last.pose.aboard.map(|a| a.space);
    let dt = last.at.saturating_duration_since(prev.at).as_secs_f32();
    if !same_space || !dt.is_finite() || dt <= 1e-4 {
        return MotionState::default();
    }
    let p0 = prev.pose.aboard.map_or(prev.pose.feet, |a| a.feet);
    let p1 = last.pose.aboard.map_or(last.pose.feet, |a| a.feet);
    let rel_vel: [f32; 3] =
        std::array::from_fn(|i| ((p1[i] - p0[i]) / dt).clamp(-MAX_REL_SPEED, MAX_REL_SPEED));
    let mode = if rel_vel.iter().any(|v| v.abs() > 0.05) {
        MotionMode::Active
    } else {
        MotionMode::Passive
    };
    MotionState {
        mode,
        rel_vel,
        constraint_active: false,
    }
}

#[cfg(test)]
mod tests;
