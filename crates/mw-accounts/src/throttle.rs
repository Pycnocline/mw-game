//! 限速：同一账号连续输错后锁一段时间，全服认证次数另设上限以保护服务端算力。

use std::collections::HashMap;
use std::time::Duration;

const FREE_FAILURES: u32 = 5;
const FIRST_LOCK: Duration = Duration::from_secs(30);
const MAX_LOCK: Duration = Duration::from_secs(15 * 60);
const WINDOW: Duration = Duration::from_secs(10);
const PER_WINDOW: u32 = 30;
const MAX_TRACKED: usize = 4096;

#[derive(Default)]
pub(crate) struct Throttle {
    failures: HashMap<String, (u32, Duration)>,
    window: Option<(Duration, u32)>,
}

impl Throttle {
    /// 记一次尝试；账号被锁或全服超限时返回 `false`。
    pub(crate) fn admit(&mut self, name: &str, now: Duration) -> bool {
        if self
            .failures
            .get(name)
            .is_some_and(|&(_, until)| now < until)
        {
            return false;
        }
        let (start, count) = self.window.get_or_insert((now, 0));
        if now.saturating_sub(*start) >= WINDOW {
            (*start, *count) = (now, 0);
        }
        *count += 1;
        *count <= PER_WINDOW
    }

    pub(crate) fn fail(&mut self, name: &str, now: Duration) {
        if self.failures.len() >= MAX_TRACKED {
            self.failures.retain(|_, &mut (_, until)| now < until);
        }
        let entry = self.failures.entry(name.to_owned()).or_insert((0, now));
        entry.0 = entry.0.saturating_add(1);
        if let Some(extra) = entry.0.checked_sub(FREE_FAILURES) {
            let lock = FIRST_LOCK.saturating_mul(1 << extra.min(8));
            entry.1 = now + lock.min(MAX_LOCK);
        }
    }

    pub(crate) fn succeed(&mut self, name: &str) {
        self.failures.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failures_lock_and_expire() {
        let mut t = Throttle::default();
        let now = Duration::ZERO;
        for _ in 0..FREE_FAILURES {
            assert!(t.admit("a", now));
            t.fail("a", now);
        }
        assert!(!t.admit("a", now));
        assert!(t.admit("b", now));
        assert!(t.admit("a", now + FIRST_LOCK));
    }

    #[test]
    fn whole_server_attempts_are_capped_per_window() {
        let mut t = Throttle::default();
        let now = Duration::ZERO;
        for i in 0..PER_WINDOW {
            assert!(t.admit(&i.to_string(), now));
        }
        assert!(!t.admit("next", now));
        assert!(t.admit("next", now + WINDOW));
    }
}
