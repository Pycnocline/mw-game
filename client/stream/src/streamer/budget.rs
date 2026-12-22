//! 主线程每帧的时间预算：重活超出预算就留到下一帧，帧时间才不会被一次加载高峰拖出尖刺。

use std::time::{Duration, Instant};

/// 一帧里收工作线程结果的时间预算。
pub(super) const COLLECT: Duration = Duration::from_micros(2500);

/// 一段工作的时间预算。至少允许做一件事，避免预算太小而饿死。
pub(super) struct Budget {
    start: Instant,
    limit: Duration,
}

impl Budget {
    pub(super) fn new(limit: Duration) -> Self {
        Budget {
            start: Instant::now(),
            limit,
        }
    }

    pub(super) fn spent(&self) -> bool {
        self.start.elapsed() >= self.limit
    }
}

/// 规划（扫描整个加载范围）的节流：换了区块立刻规划，否则隔几帧一次。
#[derive(Default)]
pub(super) struct PlanGate {
    frames: u32,
}

/// 没换区块时，两次规划之间最多隔的帧数。
const PLAN_EVERY: u32 = 8;

impl PlanGate {
    pub(super) fn due(&mut self, moved: bool) -> bool {
        self.frames += 1;
        if moved || self.frames >= PLAN_EVERY {
            self.frames = 0;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_runs_at_once_when_moving_and_every_few_frames_otherwise() {
        let mut gate = PlanGate::default();
        assert!(gate.due(true));
        let idle: Vec<bool> = (0..PLAN_EVERY * 2).map(|_| gate.due(false)).collect();
        assert_eq!(idle.iter().filter(|d| **d).count(), 2);
        assert!(!idle[0]);
        assert!(gate.due(true));
    }

    #[test]
    fn budget_expires() {
        let b = Budget::new(Duration::ZERO);
        assert!(b.spent());
        assert!(!Budget::new(Duration::from_secs(60)).spent());
    }
}
