//! 哪些时间是主动等的：限帧、窗口失焦、看不见。这些不算慢帧，也不触发自动留存。

use mw_telemetry::trace;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 从上一帧到现在主动等待的纳秒数。
static IDLE: AtomicU64 = AtomicU64::new(0);

/// 上一帧开始的时刻，和从那时起窗口有没有离开过。
struct Last {
    at: Instant,
    away: bool,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// 主动等过这么久，不算进这一帧的快慢。
pub fn waited(time: Duration) {
    IDLE.fetch_add(time.as_nanos() as u64, Relaxed);
}

/// 每帧开始时调用一次。`background` 为真表示窗口失焦；离开过就把上一帧到现在整段记成等待。
pub fn begin(now: Instant, background: bool) {
    let Ok(mut last) = LAST.lock() else { return };
    let before = last.replace(Last {
        at: now,
        away: background,
    });
    if let Some(from) = before.filter(|l| l.away || background).map(|l| l.at) {
        trace::past("away", from, now);
        waited(now.saturating_duration_since(from));
    }
}

/// 窗口看不见、没有画的时候调用。
pub fn hidden() {
    if let Some(last) = LAST.lock().ok().as_mut().and_then(|l| l.as_mut()) {
        last.away = true;
    }
}

/// 取走攒下的等待时间。
pub(super) fn take() -> u64 {
    IDLE.swap(0, Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_away_counts_until_the_first_frame_back() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        begin(at(0), false);
        begin(at(10), false);
        assert_eq!(take(), 0);
        begin(at(40), true);
        assert_eq!(take(), 30_000_000);
        begin(at(70), false);
        assert_eq!(take(), 30_000_000, "刚回来的那一帧也算");
        hidden();
        begin(at(5070), false);
        assert_eq!(take(), 5_000_000_000, "最小化期间没有帧");
        begin(at(5080), false);
        waited(Duration::from_millis(3));
        assert_eq!(take(), 3_000_000);
    }
}
