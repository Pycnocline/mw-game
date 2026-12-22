//! 送出的帧不要超过屏幕能显示的：超出的部分只会把画面撕开。

use std::time::{Duration, Instant};
use winit::window::Window;

/// 隔这么久重新问一次屏幕刷新率（窗口可能被拖到另一块屏幕）。
const ASK: Duration = Duration::from_secs(2);
/// 真实帧低于它插帧就看着不对，见 `mw_graphics::framegen`；留了余量。
const LEAST: u32 = 56;
/// 真实帧能到刷新率的这么多就不插：把真实帧压到一半再补回来，不如直接看真实的。
/// 低于后一个数才接着插，免得来回跳。
const NEAR: (f32, f32) = (0.8, 0.7);

/// 真实帧该怎么限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// 不用限，或不知道屏幕刷新率。
    Free,
    /// 限到这么多，加上生成帧正好填满屏幕。
    Cap(u32),
    /// 屏幕太慢，多送的显示不出来。
    TooFew(u32),
    /// 真实帧已经接近屏幕上限。
    CaughtUp(u32),
}

#[derive(Default)]
pub struct Screen {
    asked: Option<Instant>,
    hz: Option<u32>,
    caught_up: bool,
}

impl Screen {
    /// 窗口所在屏幕每秒刷新多少次；系统不说就是 `None`。
    pub fn hz(&mut self, window: &Window) -> Option<u32> {
        if self.asked.is_none_or(|at| at.elapsed() >= ASK) {
            self.asked = Some(Instant::now());
            let monitor = window.current_monitor();
            let rate = monitor.and_then(|m| m.refresh_rate_millihertz());
            self.hz = rate.map(|mhz| (mhz + 500) / 1000).filter(|&hz| hz > 0);
        }
        self.hz
    }

    /// `possible` 是不限帧时每秒能画出的真实帧。
    pub fn plan(&mut self, hz: Option<u32>, possible: f32) -> Plan {
        let Some(hz) = hz else { return Plan::Free };
        if hz / 2 < LEAST {
            return Plan::TooFew(hz);
        }
        let near = if self.caught_up { NEAR.1 } else { NEAR.0 };
        self.caught_up = possible >= hz as f32 * near;
        match () {
            () if self.caught_up => Plan::CaughtUp(hz),
            () if possible * 2. > hz as f32 => Plan::Cap(hz / 2),
            () => Plan::Free,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_fill_the_screen_without_going_over() {
        let mut s = Screen::default();
        assert_eq!(s.plan(None, 120.), Plan::Free);
        assert_eq!(s.plan(Some(60), 120.), Plan::TooFew(60));
        assert_eq!(s.plan(Some(240), 110.), Plan::Free);
        assert_eq!(s.plan(Some(240), 140.), Plan::Cap(120));
        assert_eq!(s.plan(Some(165), 120.), Plan::Cap(82));
        assert_eq!(s.plan(Some(144), 120.), Plan::CaughtUp(144));
        assert_eq!(s.plan(Some(144), 105.), Plan::CaughtUp(144), "留一段余量");
        assert_eq!(s.plan(Some(144), 95.), Plan::Cap(72));
        assert_eq!(s.plan(Some(144), 105.), Plan::Cap(72));
    }
}
