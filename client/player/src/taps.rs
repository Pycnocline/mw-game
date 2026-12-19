//! 连按检测与疾跑锁定：双击空格开关飞行，按一下疾跑键或双击前进键进入疾跑直到停下。

use crate::input::MoveInput;
use glam::Vec2;

/// 一个按键的连按检测。必须先松开再按下才算第二下。
#[derive(Clone, Debug)]
pub struct DoubleTap {
    since: f32,
    was_down: bool,
}

impl Default for DoubleTap {
    fn default() -> Self {
        Self {
            since: f32::INFINITY,
            was_down: false,
        }
    }
}

impl DoubleTap {
    /// 每帧调用。本帧刚按下且离上一次按下不超过 `window` 秒时返回 `true`。
    pub fn update(&mut self, down: bool, dt: f32, window: f32) -> bool {
        self.since += dt;
        let pressed = down && !self.was_down;
        self.was_down = down;
        if !pressed {
            return false;
        }
        if self.since <= window {
            self.since = f32::INFINITY;
            true
        } else {
            self.since = 0.0;
            false
        }
    }

    /// 清空连按计时与上一帧按下状态。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// 疾跑锁定：进入后不必一直按住疾跑键，松开前进、潜行或撞停时结束。
#[derive(Clone, Debug, Default)]
pub struct Sprint {
    latched: bool,
    age: f32,
    forward_tap: DoubleTap,
}

impl Sprint {
    pub fn latched(&self) -> bool {
        self.latched
    }

    /// 清空疾跑锁定与前进连按状态。
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// 返回本帧生效的疾跑标志。`pressed` 是疾跑键本帧刚按下，`speed` 是当前水平速度。
    pub fn update(
        &mut self,
        m: &MoveInput,
        pressed: bool,
        horizontal: Vec2,
        dt: f32,
        window: f32,
    ) -> bool {
        let tapped = self.forward_tap.update(m.forward > 0.5, dt, window);
        if (pressed || tapped) && m.forward > 0.1 && !m.sneak {
            self.latched = true;
            self.age = 0.0;
        }
        self.age += dt;
        if m.forward <= 0.1 || m.sneak || (self.age > 0.3 && horizontal.length() < 1.5) {
            self.latched = false;
        }
        m.sprint || self.latched
    }
}
