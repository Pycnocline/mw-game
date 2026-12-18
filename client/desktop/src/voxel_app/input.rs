//! 体素局里叠加界面的输入：键盘分流、鼠标拖动和点击、鼠标与输入法的占用切换。

use super::{status, Play};
use crate::overlay::Press;
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, KeyEvent, MouseButton},
    keyboard::PhysicalKey,
};

impl Play {
    /// 键盘事件：先给叠加界面（聊天、地图、T 和 / 等快捷键），用不上的再交给游戏。
    pub(super) fn keyboard(&mut self, event: KeyEvent) {
        let PhysicalKey::Code(raw) = event.physical_key else {
            return;
        };
        // 按键设置页等新键时，这个键只用来改键（Esc 留给界面取消）。
        if event.state == ElementState::Pressed
            && !event.repeat
            && raw != winit::keyboard::KeyCode::Escape
            && self.vui.ui.ui.listening_key()
        {
            self.vui.ui.ui.bind_key(&format!("{raw:?}"));
            return;
        }
        let Some(k) = super::binds::translate(&self.vui.ui.ui.settings.keys, raw) else {
            return;
        };
        if event.state == ElementState::Released {
            self.keys.remove(&k);
            return;
        }
        if self.respawn_key(k, event.repeat) {
            return;
        }
        let in_play = self.locked && !self.vui.ui.open();
        match self
            .overlay
            .key(k, event.text.as_deref(), event.repeat, in_play)
        {
            Press::Used(Some(sent)) => self.overlay.submit(sent, &mut self.game, &mut self.vui.ui),
            Press::Used(None) => {}
            Press::Pass if !event.repeat => self.key_down(k),
            Press::Pass => {}
        }
    }

    /// Q 丢出手里一件，Ctrl+Q 丢出整组。界面打开或鼠标没抓住时不丢。
    pub(super) fn throw_key(&mut self) {
        if !self.locked || self.vui.ui.open() {
            return;
        }
        let whole = self.keys.contains(&winit::keyboard::KeyCode::ControlLeft);
        let game = &mut self.game;
        self.vui.ui.with_survival(|s| game.throw_held(s, whole));
    }

    pub(super) fn cursor_moved(&mut self, pos: PhysicalPosition<f64>) {
        let k = self.window.scale_factor() as f32;
        let now = (pos.x as f32 / k, pos.y as f32 / k);
        let (dx, dy) = (now.0 - self.cursor.0, now.1 - self.cursor.1);
        self.cursor = now;
        if self.overlay.map.open {
            self.overlay.map.hover = Some(now);
            if self.left_down {
                self.overlay.map.drag(dx, dy);
            }
        }
    }

    /// 聊天或地图打开时的鼠标点击。全屏地图上右键加路标。
    pub(super) fn overlay_click(&mut self, button: MouseButton, down: bool) {
        if !(down && button == MouseButton::Right && self.overlay.map.open) {
            return;
        }
        let size = self.window.inner_size();
        let k = self.window.scale_factor() as f32;
        let screen = (size.width as f32 / k, size.height as f32 / k);
        let info = status::hud_info(&self.game, &self.vui.ui, None, ("", 0., None));
        if let Some(note) = self.overlay.waypoint_at_hover(screen, &info) {
            self.notice = (
                note,
                std::time::Instant::now() + std::time::Duration::from_secs(3),
            );
        }
    }

    /// 聊天或地图开着就释放鼠标；聊天开着才启用输入法。每帧调用。
    pub(super) fn sync_overlay(&mut self) {
        let free = self.overlay.captures();
        if free != self.free {
            self.free = free;
            if free {
                self.keys.clear();
                self.grab(false);
            } else if !self.vui.ui.open() {
                self.grab(true);
            }
        }
        let ime = self.overlay.chat.is_open();
        if ime != self.ime {
            self.ime = ime;
            self.window.set_ime_allowed(ime);
        }
    }
}
