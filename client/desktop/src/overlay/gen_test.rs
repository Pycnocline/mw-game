//! 插帧测试：F3+L 把真实帧锁在固定的帧率，F3+K 临时开关插帧。
//! 只管这一次游玩，不写进设置，离开世界就没了。

/// F3+L 依次选的真实帧率，0 表示不锁。
const LOCKS: [u32; 4] = [0, 30, 40, 60];

#[derive(Default)]
pub struct GenTest {
    lock: usize,
    forced: Option<bool>,
    flip: bool,
}

impl GenTest {
    /// 换下一档锁定。
    pub fn next_lock(&mut self) {
        self.lock = (self.lock + 1) % LOCKS.len();
    }

    /// 请求把插帧反过来；原来开没开只有设置知道，由窗口循环处理。
    pub fn flip(&mut self) {
        self.flip = true;
    }

    /// 当前算法没有插帧指引，丢弃这次按键，不影响帧率锁和之前的选择。
    pub fn cancel_flip(&mut self) {
        self.flip = false;
    }

    /// 取走请求。`setting` 是设置里的开关。返回真表示刚改过。
    pub fn apply_flip(&mut self, setting: bool) -> bool {
        let asked = std::mem::take(&mut self.flip);
        if asked {
            self.forced = Some(!self.wants(setting));
        }
        asked
    }

    /// 试玩场景进场时直接开着插帧，并按屏幕选一档锁定：送出的帧不超过屏幕能显示的。
    #[cfg(any(test, feature = "trials"))]
    pub fn demo(&mut self, screen: Option<u32>) {
        self.forced = Some(true);
        self.lock = if screen.is_some_and(|hz| hz < 110) {
            1
        } else {
            3
        };
    }

    /// 插帧用不了时停掉测试。
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// 真实帧锁在多少，没锁为 `None`。
    pub fn lock(&self) -> Option<u32> {
        Some(LOCKS[self.lock]).filter(|&fps| fps > 0)
    }

    /// 现在要不要插帧。
    pub fn wants(&self, setting: bool) -> bool {
        self.forced.unwrap_or(setting)
    }

    /// 正在测试，屏幕上要一直写明状态。
    pub fn active(&self) -> bool {
        self.forced.is_some() || self.lock > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_cycle_and_the_switch_starts_from_the_setting() {
        let mut t = GenTest::default();
        assert!(!t.active() && t.wants(true) && !t.wants(false));
        let mut seen = Vec::new();
        for _ in 0..4 {
            t.next_lock();
            seen.push(t.lock());
        }
        assert_eq!(seen, [Some(30), Some(40), Some(60), None]);
        assert!(!t.apply_flip(true), "没按就不变");
        t.flip();
        assert!(t.apply_flip(true) && !t.wants(true));
        t.flip();
        assert!(t.apply_flip(true) && t.wants(true) && t.active());
        t.flip();
        t.cancel_flip();
        assert!(!t.apply_flip(false) && t.wants(false));
        t.stop();
        assert!(!t.active());
    }

    #[test]
    fn the_trial_never_sends_more_than_the_screen_shows() {
        for (hz, lock) in [(60, 30), (75, 30), (120, 60), (240, 60)] {
            let mut t = GenTest::default();
            t.demo(Some(hz));
            assert_eq!(t.lock(), Some(lock), "{hz}");
            assert!(lock * 2 <= hz);
        }
    }
}
