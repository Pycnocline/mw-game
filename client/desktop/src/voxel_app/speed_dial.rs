//! 按住调速键时的飞行速度条：鼠标左右与滚轮改数值，松开保存。画法在 `overlay::dial_draw`。

use super::Play;
use crate::overlay::dial::{speed_at, spot_of};
use glam::Vec2;

/// 鼠标横移这么多像素走完整条。
const TRAVEL: f32 = 600.0;
/// 滚轮一格走的长度。
const NOTCH: f32 = 0.05;

impl Play {
    /// 每帧一次。`held` 为真时吃掉鼠标增量和滚轮；从按着变成松开时存设置。
    pub(super) fn tune_flight(&mut self, held: bool, mouse: &mut Vec2, scroll: &mut i32) {
        if held {
            let saved = self.vui.ui.ui.settings.fly_speed;
            let spot = self.overlay.speed_dial.unwrap_or_else(|| spot_of(saved));
            let spot = (spot + mouse.x / TRAVEL - *scroll as f32 * NOTCH).clamp(0.0, 1.0);
            self.overlay.speed_dial = Some(spot);
            self.vui.ui.ui.settings.fly_speed = speed_at(spot);
            *mouse = Vec2::ZERO;
            *scroll = 0;
        } else if self.overlay.speed_dial.take().is_some() {
            self.save_settings_now();
        }
        self.game.set_fly_speed(self.vui.ui.ui.settings.fly_speed);
    }
}
