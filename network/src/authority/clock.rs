//! 服务的运行时钟：在场租约、限速与入场时间都按它算，暂停时一起停住。

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug)]
struct Inner {
    started: Instant,
    /// 正在暂停的话，从什么时候开始。
    paused: Option<Instant>,
}

/// 可暂停的运行时长。克隆出来的各份共用同一只钟。
#[derive(Clone, Debug)]
pub(super) struct Clock(Arc<Mutex<Inner>>);

impl Default for Clock {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Inner {
            started: Instant::now(),
            paused: None,
        })))
    }
}

impl Clock {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 开服以来的运行时长，不含暂停的时间。
    pub(super) fn elapsed(&self) -> Duration {
        let inner = self.lock();
        let now = inner.paused.unwrap_or_else(Instant::now);
        now.saturating_duration_since(inner.started)
    }

    /// 停住或继续。重复调用没有影响。
    pub(super) fn set_paused(&self, paused: bool) {
        let mut inner = self.lock();
        match (inner.paused, paused) {
            (None, true) => inner.paused = Some(Instant::now()),
            (Some(since), false) => {
                inner.started += since.elapsed();
                inner.paused = None;
            }
            _ => {}
        }
    }

    pub(super) fn is_paused(&self) -> bool {
        self.lock().paused.is_some()
    }
}

/// 测试里把钟往前拨。
#[cfg(test)]
impl std::ops::SubAssign<Duration> for Clock {
    fn sub_assign(&mut self, by: Duration) {
        self.lock().started -= by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_clock_stands_still_for_every_copy() {
        let mut clock = Clock::default();
        let copy = clock.clone();
        clock.set_paused(true);
        clock.set_paused(true);
        let at = copy.elapsed();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(copy.elapsed(), at);
        copy.set_paused(false);
        assert!(!clock.is_paused());
        assert!(
            clock.elapsed() < at + Duration::from_millis(20),
            "暂停的时间算进来了"
        );
        clock -= Duration::from_secs(5);
        assert!(copy.elapsed() >= Duration::from_secs(5));
    }
}
