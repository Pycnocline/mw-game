//! 会话里和走路有关的部分：记下走过的路，把服务端的回复变成该怎么纠正。
use crate::trail::{Trail, Unconfirmed};
use crate::{NetSession, PlayerPose, PredictionId, SessionEvent, SessionState};
use mw_network::authority::FarLand;
use mw_world::BlockPos;
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Instant;
use tokio::sync::watch;

#[derive(Default)]
struct State {
    trail: Trail,
    /// 发出去还没有结果的命令。
    asked: BTreeSet<PredictionId>,
}

pub(crate) struct Walk {
    state: Mutex<State>,
    out: watch::Sender<Unconfirmed>,
}

impl Walk {
    pub(crate) fn new() -> (Self, watch::Receiver<Unconfirmed>) {
        let (out, rx) = watch::channel(Unconfirmed::default());
        let state = Mutex::default();
        (Self { state, out }, rx)
    }

    /// 发出了一条命令。结果回来之前，本机走的路可能经过服务端还没改的方块。
    pub(crate) fn asked(&self, id: PredictionId) {
        if let Ok(mut state) = self.state.lock() {
            state.asked.insert(id);
        }
    }

    fn publish(&self, state: &State, serial: u64) {
        let unsettled = !state.asked.is_empty();
        self.out
            .send_replace(state.trail.unconfirmed(serial, unsettled));
    }
}

impl NetSession {
    /// 画远处地形用的世界种子；服务端没给时为 `None`。
    pub fn far_land(&self) -> Option<FarLand> {
        self.source.land()
    }

    /// 服务端开放的水平区块半径，视距超过它的部分要不到区块。
    pub fn open_radius(&self) -> Option<i32> {
        self.source.open_radius()
    }

    /// 每帧交来此刻的位姿；走过的路由会话记下，逐步报给服务端。失去碰撞基线时传空。
    pub fn set_pose(&self, pose: Option<PlayerPose>) {
        self.set_pose_with_motion(pose, None);
    }

    /// 每帧交来此刻的位姿与可选运动元数据（未传时由相邻步位移与耗时自动推导）。
    pub fn set_pose_with_motion(
        &self,
        pose: Option<PlayerPose>,
        motion: Option<mw_network::authority::MotionState>,
    ) {
        let serial = self.spawn_serial.load(Ordering::Relaxed);
        self.pose.send_replace((serial, pose));
        let Ok(mut state) = self.walk.state.lock() else {
            return;
        };
        let changed = match pose {
            Some(pose) => state.trail.record_with_motion(pose, motion, Instant::now()),
            None => {
                state.trail.clear();
                true
            }
        };
        if changed {
            self.walk.publish(&state, serial);
        }
    }

    /// 照 [`crate::Correction::after`] 重走之后，交回每一步实际到达的脚底位置。
    pub fn retrace(&self, feet: &[[f32; 3]]) {
        if let Ok(mut state) = self.walk.state.lock() {
            state.trail.retrace(feet);
            self.walk
                .publish(&state, self.spawn_serial.load(Ordering::Relaxed));
        }
    }

    /// 从收到的事件更新确认进度；服务端改了位置时填上怎么走。
    pub(crate) fn track_walk(&self, ev: &mut SessionEvent) {
        let Ok(mut state) = self.walk.state.lock() else {
            return;
        };
        match ev {
            SessionEvent::Spawn { .. } => state.trail.clear(),
            SessionEvent::CommandAck { prediction, .. }
            | SessionEvent::CommandErr { prediction, .. } => {
                state.asked.remove(prediction);
            }
            SessionEvent::StateChanged(now) if !matches!(now, SessionState::Connected { .. }) => {
                state.asked.clear();
            }
            SessionEvent::Presence {
                settled,
                own,
                correction,
                ..
            } => {
                *correction = state.trail.hear(*settled, *own, Instant::now());
                if correction.is_some() {
                    // 多半是本机那里的方块过时了，马上重取。
                    let [x, y, z] = own.feet.map(|v| v.floor() as i32);
                    let around = [
                        [0, 0, 0],
                        [1, 0, 0],
                        [-1, 0, 0],
                        [0, 0, 1],
                        [0, 0, -1],
                        [0, -1, 0],
                        [0, 2, 0],
                    ];
                    let near: BTreeSet<_> = around
                        .map(|d| BlockPos::new(x, y, z).offset(d).chunk())
                        .into();
                    self.refresh_chunks(near.into_iter().collect());
                }
            }
            _ => return,
        }
        // 序号在入场事件之后才加一，那时的路已经清空，下一次 `set_pose` 会重新交出去。
        self.walk
            .publish(&state, self.spawn_serial.load(Ordering::Relaxed));
    }
}
