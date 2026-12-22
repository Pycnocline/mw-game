//! 出帧节奏的唯一控制点：下一帧何时开始，窗口退到后台时降到多少。
//!
//! 只管时间，不碰世界和显卡。以后要在帧间插入生成帧，也从这里排时刻。

use std::time::{Duration, Instant};
use winit::{event::WindowEvent, window::Window};

/// 失去焦点时的画面帧率，也是看不见窗口时推进模拟的节奏。
pub(crate) const BACKGROUND_FPS: u32 = 30;

/// 忙等余量的上下限。下限盖住常见的唤醒误差，上限是系统计时粗糙时的兜底。
const SPIN_MIN: Duration = Duration::from_micros(500);
const SPIN_MAX: Duration = Duration::from_micros(1500);

/// 后台节拍落后时两拍之间的最短间隔。
const BREATHER: Duration = Duration::from_millis(5);

pub(crate) struct Pacer {
    next: Instant,
    /// 睡眠提前多少醒来，按实际睡过头的量调整。
    spin: Duration,
    focused: bool,
    occluded: bool,
    hidden: bool,
}

impl Pacer {
    /// 只有收到失焦事件才降帧：没有窗口管理器时系统可能从不报告焦点。
    pub(crate) fn new() -> Self {
        Self {
            next: Instant::now(),
            spin: SPIN_MAX,
            focused: true,
            occluded: false,
            hidden: false,
        }
    }

    /// 记下焦点和遮挡变化。
    pub(crate) fn on_event(&mut self, event: &WindowEvent) {
        match *event {
            WindowEvent::Focused(focused) => self.focused = focused,
            WindowEvent::Occluded(occluded) => self.occluded = occluded,
            _ => {}
        }
    }

    /// 重新判断窗口是否看不见。刚从看不见变回可见时返回真，调用方要重新申请重绘。
    pub(crate) fn refresh(&mut self, window: &Window) -> bool {
        let size = window.inner_size();
        // 查询是否最小化在部分系统上要往返一次，只在失焦时问。
        let hidden = self.occluded
            || size.width == 0
            || size.height == 0
            || (!self.focused && window.is_minimized() == Some(true));
        std::mem::replace(&mut self.hidden, hidden) && !hidden
    }

    /// 窗口最小化或被系统告知完全看不见：不画，只推进模拟。
    pub(crate) fn hidden(&self) -> bool {
        self.hidden
    }

    /// 可见时仍需周期检查（失焦时系统未必发尺寸事件）。
    pub(crate) fn background(&self) -> bool {
        self.hidden || !self.focused
    }

    /// 画完一个真实帧后调用：按帧率上限补足这一帧的时间。`cap` 为 0 表示玩家没有设上限。
    pub(crate) fn wait(&mut self, cap: u32) {
        let cap = effective_cap(cap, self.focused);
        if cap == 0 {
            self.next = Instant::now();
            return;
        }
        let now = Instant::now();
        let (next, wait) = schedule(self.next, now, interval(cap));
        self.next = next;
        if !wait {
            return;
        }
        if !self.focused {
            // 后台不在乎一两毫秒的抖动，整段睡掉。
            std::thread::sleep(next.saturating_duration_since(now));
            return;
        }
        wait_until(next, &mut self.spin);
    }

    /// 看不见时的模拟节拍：到点返回真并排下一拍。
    pub(crate) fn tick_due(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        let step = interval(BACKGROUND_FPS);
        // 单拍超时也留一点空档，不背靠背占满一个核心。
        self.next = (self.next + step).max(now + BREATHER);
        true
    }

    /// 下一拍的时刻。
    pub(crate) fn next_tick(&self) -> Instant {
        self.next
    }
}

/// 等到指定时刻：先睡到差 `spin`，剩下忙等，并按睡过头的量调整 `spin`。
/// 不依赖窗口，别的线程要自己排呈现时刻时也能用。
pub(crate) fn wait_until(deadline: Instant, spin: &mut Duration) {
    let left = deadline.saturating_duration_since(Instant::now());
    if let Some(sleep) = left.checked_sub(*spin) {
        let before = Instant::now();
        std::thread::sleep(sleep);
        *spin = adapt(*spin, before.elapsed().saturating_sub(sleep));
    } else {
        // 这一帧没睡也要回落，否则一次大抖动后高帧率下会一直全程忙等。
        *spin = adapt(*spin, Duration::ZERO);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

fn interval(fps: u32) -> Duration {
    Duration::from_secs_f64(1. / f64::from(fps))
}

fn effective_cap(user: u32, focused: bool) -> u32 {
    match (focused, user) {
        (true, cap) => cap,
        (false, 0) => BACKGROUND_FPS,
        (false, cap) => cap.min(BACKGROUND_FPS),
    }
}

/// 下一帧的时刻，以及是否需要等。落后太多就不追赶，免得解除卡顿后猛冲。
fn schedule(previous: Instant, now: Instant, step: Duration) -> (Instant, bool) {
    let next = previous + step;
    if next < now {
        (now, false)
    } else {
        (next, true)
    }
}

/// 余量立刻跟上最近一次睡过头的量，之后慢慢回落。
fn adapt(spin: Duration, overshoot: Duration) -> Duration {
    (overshoot + SPIN_MIN / 2)
        .max(spin - spin / 128)
        .clamp(SPIN_MIN, SPIN_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_loss_caps_at_thirty_and_keeps_lower_user_caps() {
        assert_eq!(effective_cap(0, true), 0);
        assert_eq!(effective_cap(240, true), 240);
        assert_eq!(effective_cap(0, false), 30);
        assert_eq!(effective_cap(240, false), 30);
        assert_eq!(effective_cap(30, false), 30);
    }

    #[test]
    fn a_new_pacer_is_foreground_until_told_otherwise() {
        let mut p = Pacer::new();
        assert!(!p.background());
        p.on_event(&WindowEvent::Focused(false));
        assert!(p.background() && !p.hidden());
        p.on_event(&WindowEvent::Focused(true));
        assert!(!p.background());
    }

    #[test]
    fn late_frames_do_not_cause_a_burst() {
        let t = Instant::now();
        let step = Duration::from_millis(10);
        assert_eq!(schedule(t, t, step), (t + step, true));
        let late = t + Duration::from_millis(50);
        assert_eq!(schedule(t, late, step), (late, false));
    }

    #[test]
    fn spin_margin_tracks_oversleep_within_bounds() {
        assert_eq!(adapt(SPIN_MIN, Duration::from_millis(9)), SPIN_MAX);
        let mut spin = SPIN_MAX;
        for _ in 0..2000 {
            spin = adapt(spin, Duration::from_micros(50));
        }
        assert_eq!(spin, SPIN_MIN);
        assert_eq!(
            adapt(SPIN_MIN, Duration::from_micros(500)),
            Duration::from_micros(750)
        );
    }

    #[test]
    fn hidden_ticks_run_at_the_background_rate() {
        let mut p = Pacer::new();
        let t = p.next_tick();
        let step = interval(BACKGROUND_FPS);
        assert!(p.tick_due(t));
        assert!(!p.tick_due(t + step / 2));
        assert!(p.tick_due(t + step));
        // 停了很久之后只补一拍，之后照常。
        let late = t + step * 100;
        assert!(p.tick_due(late));
        assert_eq!(p.next_tick(), late + BREATHER);
    }
}
