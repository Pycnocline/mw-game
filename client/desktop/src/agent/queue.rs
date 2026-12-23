//! 跨帧代理任务状态机：按实时秒或帧数推进，不阻塞渲染主循环。

use super::parse::ActReq;
use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 跨帧执行的任务。
pub enum ActiveTask {
    /// 持续按住逻辑输入，到期后释放并应答。
    Act {
        req: ActReq,
        started: bool,
        elapsed: Duration,
        target: Duration,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// 等待实时秒数后应答。
    Wait {
        elapsed: Duration,
        target: Duration,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// 等待指定渲染帧数后应答。
    Frames {
        remaining: u32,
        total: u32,
        reply: mpsc::Sender<Value>,
    },
    /// 等待一次 `queue_action` 在下一模拟步产出结果后应答。
    ActionWait {
        sent_frames: u32,
        reply: mpsc::Sender<Value>,
    },
    /// 触发一次右键交互脉冲后松开。
    Interact {
        sent_press: bool,
        frames_left: u32,
        reply: mpsc::Sender<Value>,
    },
}

/// 单帧推进的阶段结果。
pub enum TickStep {
    /// 本帧尚未结束，继续保持。
    Pending,
    /// `Act` 任务需要立即按下绑定输入。
    StartAct,
    /// `Act` 任务结束，需要释放绑定输入并发送回复。
    FinishAct {
        act: ActReq,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// `Wait` 任务结束。
    FinishWait {
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// `Frames` 任务结束。
    FinishFrames {
        total: u32,
        reply: mpsc::Sender<Value>,
    },
    /// `Interact` 任务需按下右键。
    PressInteract,
    /// `Interact` 任务需松开右键并结束。
    FinishInteract { reply: mpsc::Sender<Value> },
    /// `ActionWait` 任务需轮询 `ActionResult`（`timed_out` 表示超过等待帧数）。
    PollAction {
        timed_out: bool,
        reply: mpsc::Sender<Value>,
    },
}

/// 代理跨帧任务槽（同一时刻最多运行一个阻塞型任务，其余排队等待）。
#[derive(Default)]
pub struct TaskRunner {
    active: Option<ActiveTask>,
    last_tick: Option<Instant>,
}

impl TaskRunner {
    /// 当前是否有正在执行的跨帧任务。
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }

    /// 取出当前 `Act` 请求的引用（用于按下或松开对应按键）。
    pub fn current_act(&self) -> Option<&ActReq> {
        match &self.active {
            Some(ActiveTask::Act { req, .. }) => Some(req),
            _ => None,
        }
    }

    /// 安装新任务（要求当前空闲）。
    pub fn start(&mut self, task: ActiveTask, now: Instant) {
        self.active = Some(task);
        self.last_tick = Some(now);
    }

    /// 取消当前任务并发送失败应答。
    pub fn cancel(&mut self, reason: &str) {
        let Some(task) = self.active.take() else {
            return;
        };
        let err = super::err_json(reason);
        match task {
            ActiveTask::Act { reply, .. }
            | ActiveTask::Wait { reply, .. }
            | ActiveTask::Frames { reply, .. }
            | ActiveTask::ActionWait { reply, .. }
            | ActiveTask::Interact { reply, .. } => {
                let _ = reply.send(err);
            }
        }
    }

    /// 推进一帧，返回本帧需要宿主执行的动作。
    pub fn tick(&mut self, now: Instant) -> TickStep {
        let dt = self
            .last_tick
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(Duration::ZERO);
        self.last_tick = Some(now);

        match self.active.as_mut() {
            None => TickStep::Pending,
            Some(ActiveTask::Act {
                started,
                elapsed,
                target,
                ..
            }) => {
                if !*started {
                    *started = true;
                    return TickStep::StartAct;
                }
                *elapsed += dt;
                if *elapsed >= *target {
                    let Some(ActiveTask::Act {
                        req,
                        events_from,
                        reply,
                        ..
                    }) = self.active.take()
                    else {
                        unreachable!()
                    };
                    TickStep::FinishAct {
                        act: req,
                        events_from,
                        reply,
                    }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Wait {
                elapsed, target, ..
            }) => {
                *elapsed += dt;
                if *elapsed >= *target {
                    let Some(ActiveTask::Wait {
                        events_from, reply, ..
                    }) = self.active.take()
                    else {
                        unreachable!()
                    };
                    TickStep::FinishWait { events_from, reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Frames { remaining, .. }) => {
                *remaining = remaining.saturating_sub(1);
                if *remaining == 0 {
                    let Some(ActiveTask::Frames { total, reply, .. }) = self.active.take() else {
                        unreachable!()
                    };
                    TickStep::FinishFrames { total, reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Interact {
                sent_press,
                frames_left,
                ..
            }) => {
                if !*sent_press {
                    *sent_press = true;
                    return TickStep::PressInteract;
                }
                *frames_left = frames_left.saturating_sub(1);
                if *frames_left == 0 {
                    let Some(ActiveTask::Interact { reply, .. }) = self.active.take() else {
                        unreachable!()
                    };
                    TickStep::FinishInteract { reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::ActionWait { sent_frames, .. }) => {
                *sent_frames += 1;
                let timed_out = *sent_frames >= 30;
                let Some(ActiveTask::ActionWait { reply, .. }) = self.active.as_ref() else {
                    unreachable!()
                };
                let reply = reply.clone();
                if timed_out {
                    self.active.take();
                }
                TickStep::PollAction { timed_out, reply }
            }
        }
    }

    /// `ActionWait` 在收到结果后结束。
    pub fn finish_action_wait(&mut self) {
        if matches!(self.active, Some(ActiveTask::ActionWait { .. })) {
            self.active.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn act_starts_holds_and_releases_after_duration() {
        let mut runner = TaskRunner::default();
        let (tx, _rx) = mpsc::channel();
        let t0 = Instant::now();
        let req = ActReq {
            forward: true,
            back: false,
            left: false,
            right: false,
            jump: false,
            sneak: false,
            sprint: false,
            attack: false,
            use_item: false,
            pick: false,
            slot: None,
            scroll: 0,
            seconds: 0.2,
        };
        runner.start(
            ActiveTask::Act {
                req,
                started: false,
                elapsed: Duration::ZERO,
                target: Duration::from_millis(200),
                events_from: 0,
                reply: tx,
            },
            t0,
        );
        assert!(matches!(runner.tick(t0), TickStep::StartAct));
        assert!(matches!(
            runner.tick(t0 + Duration::from_millis(100)),
            TickStep::Pending
        ));
        assert!(matches!(
            runner.tick(t0 + Duration::from_millis(250)),
            TickStep::FinishAct { .. }
        ));
        assert!(!runner.busy());
    }

    #[test]
    fn frames_countdown_finishes_on_exact_frame() {
        let mut runner = TaskRunner::default();
        let (tx, _rx) = mpsc::channel();
        let t0 = Instant::now();
        runner.start(
            ActiveTask::Frames {
                remaining: 2,
                total: 2,
                reply: tx,
            },
            t0,
        );
        assert!(matches!(runner.tick(t0), TickStep::Pending));
        assert!(matches!(
            runner.tick(t0),
            TickStep::FinishFrames { total: 2, .. }
        ));
        assert!(!runner.busy());
    }
}
