//! 体素局里叠加界面的输入：键盘分流、鼠标拖动和点击、鼠标与输入法的占用切换。

use super::{status, Play};
use crate::overlay::Press;
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, KeyEvent, MouseButton},
    keyboard::{KeyCode as Key, PhysicalKey},
};

/// 输入法组字时归输入法处理的编辑键。
fn is_edit_key(k: Key) -> bool {
    matches!(
        k,
        Key::Enter
            | Key::NumpadEnter
            | Key::Escape
            | Key::Backspace
            | Key::Delete
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::Tab
            | Key::Space
    )
}

impl Play {
    /// 键盘事件：先给叠加界面（聊天、地图、T 和 / 等快捷键），用不上的再交给游戏。
    pub(super) fn keyboard(&mut self, event: KeyEvent) {
        let PhysicalKey::Code(raw) = event.physical_key else {
            return;
        };
        self.pad.notify_keyboard_mouse();
        let down = event.state == ElementState::Pressed;
        self.input.track(raw, down);
        if self.command_key(raw, down, event.repeat) {
            return;
        }
        let chord = self.input.chord(raw);
        let window = self.vui.ui.open();
        // 按键设置页等新键时，这个键只用来改键（Esc 留给界面取消）。
        if self.vui.ui.ui.listening_key() && raw != Key::Escape {
            if let Some(name) = self.input.capture(raw, down).filter(|_| !event.repeat) {
                self.vui.ui.ui.bind_key(&name);
                self.save_settings_now();
            }
            return;
        }
        let keys = &self.vui.ui.ui.settings.keys;
        // 全屏切换任何时候都认，聊天框开着也一样。
        if super::binds::translate(keys, raw, &chord, window) == Some(Key::F11) {
            if down && !event.repeat {
                self.toggle_fullscreen();
            }
            return;
        }
        // 聊天框开着时键盘只属于输入：不经过改键翻译，输入法组字期间的编辑键留给输入法。
        if self.overlay.chat.is_open() {
            if !(self.preedit && is_edit_key(raw)) {
                self.press_key(raw, event.text.as_deref(), event.repeat, down);
            }
            return;
        }
        // 正在按键页搜索框里打字时，不触发任何快捷键。
        if self.vui.ui.ui.keys_typing() {
            return;
        }
        if let Some(a) = super::binds::pointer_action(keys, &chord, window) {
            if !event.repeat {
                self.pointer_button(a, down);
            }
            return;
        }
        if !event.repeat && self.extension_key(&chord, down) {
            return;
        }
        let released = if down { None } else { self.input.release(raw) };
        let keys = &self.vui.ui.ui.settings.keys;
        let Some(k) = released.or_else(|| super::binds::translate(keys, raw, &chord, window))
        else {
            return;
        };
        if down {
            self.input.press(raw, k);
        }
        self.press_key(k, event.text.as_deref(), event.repeat, down);
    }

    /// 输入法事件：提交的文字进聊天框，并记录是否正在组字。
    pub(super) fn ime_event(&mut self, ime: winit::event::Ime) {
        use winit::event::Ime;
        match ime {
            Ime::Commit(text) => {
                self.preedit = false;
                self.overlay.commit(&text);
            }
            Ime::Preedit(text, _) => self.preedit = !text.is_empty(),
            Ime::Disabled => self.preedit = false,
            Ime::Enabled => {}
        }
    }

    /// 鼠标按下或松开：界面开着交给界面，否则按绑定当攻击、使用或别的动作。
    pub(super) fn mouse_button(&mut self, button: MouseButton, down: bool) {
        self.pad.notify_keyboard_mouse();
        if button == MouseButton::Left {
            self.left_down = down;
        }
        if self.command_mouse(button, down) {
            return;
        }
        let name = super::binds::mouse_name(button);
        let window = self.vui.ui.open();
        // 设置里等新键时，侧键等界面认不出的鼠标键直接拿来绑。
        let plain = matches!(
            button,
            MouseButton::Left | MouseButton::Right | MouseButton::Middle
        );
        if down && !plain && self.vui.ui.ui.listening_key() {
            self.vui.ui.ui.bind_key(&name);
            self.save_settings_now();
            return;
        }
        let focus = self.overlay.focus(self.vui.ui.open());
        if focus.owned_by("ui") {
            // 界面接管鼠标，点击交给界面。
        } else if focus.captured() {
            self.overlay_click(button, down);
        } else if down && !self.locked {
            self.grab(true);
        } else {
            let keys = &self.vui.ui.ui.settings.keys;
            match keys.action_in(&name, window) {
                Some(
                    a @ (mw_ui::Action::Attack | mw_ui::Action::Use | mw_ui::Action::PickBlock),
                ) => self.pointer_button(a, down),
                Some(_) => {
                    if let Some(k) = super::binds::mapped_key(keys, &name, window) {
                        self.press_key(k, None, false, down);
                    }
                }
                None => {}
            }
        }
    }

    /// 攻击或使用：只在游玩中（鼠标已捕获、没开界面和叠加层）生效。
    pub(super) fn pointer_button(&mut self, a: mw_ui::Action, down: bool) {
        let active = self.locked && !self.overlay.focus(self.vui.ui.open()).captured();
        match a {
            mw_ui::Action::Attack => self.attack = down && active,
            mw_ui::Action::Use => {
                self.using = down && active;
                self.use_pressed |= down && active;
            }
            mw_ui::Action::PickBlock => self.pick |= down && active,
            _ => {}
        }
    }

    /// 一个已翻成功能原键的按下或松开。
    pub(super) fn press_key(
        &mut self,
        k: winit::keyboard::KeyCode,
        text: Option<&str>,
        repeat: bool,
        down: bool,
    ) {
        if !down {
            if k == winit::keyboard::KeyCode::KeyV {
                self.vui.ui.release_wheel();
            }
            self.keys.remove(&k);
            self.overlay.key_up(k);
            return;
        }
        if self.respawn_key(k, repeat) {
            return;
        }
        let in_play = self.locked && !self.vui.ui.open();
        match self.overlay.key(k, text, repeat, in_play) {
            Press::Used(Some(sent)) => {
                if self.net.is_some() {
                    self.submit_remote(sent);
                } else {
                    self.overlay.submit(sent, &mut self.game, &mut self.vui.ui);
                }
            }
            Press::Used(None) => {}
            Press::Pass if !repeat => self.key_down(k),
            Press::Pass => {}
        }
    }

    /// Q 丢出手里一件，Ctrl+Q 丢出整组。界面打开或鼠标没抓住时不丢。
    pub(super) fn throw_key(&mut self) {
        if !self.locked || self.vui.ui.open() {
            return;
        }
        let whole = self.input.ctrl();
        let game = &mut self.game;
        if self.net.is_some() {
            self.vui.ui.with_survival(|s| game.throw_held(s, whole));
        } else {
            self.vui
                .ui
                .with_survival(|s| game.queue_throw_held(s, whole));
        }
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
            self.push_notice(note);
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
        if let Some(text) = self.overlay.clipboard.take() {
            self.gui.egui_ctx().copy_text(text);
        }
        // F1 同时隐藏物品栏、准星和手持名等界面元素。
        self.vui.ui.hud = self.overlay.shown && !self.command.active();
        let ime = self.overlay.chat.is_open() || self.vui.ui.typing();
        if ime != self.ime {
            self.ime = ime;
            self.window.set_ime_allowed(ime);
        }
    }

    pub(super) fn key_down(&mut self, key: Key) {
        const DIGITS: [Key; 9] = [
            Key::Digit1,
            Key::Digit2,
            Key::Digit3,
            Key::Digit4,
            Key::Digit5,
            Key::Digit6,
            Key::Digit7,
            Key::Digit8,
            Key::Digit9,
        ];
        match key {
            // Esc 交给界面：打开暂停菜单或关闭当前界面。
            Key::Escape => {}
            Key::ControlLeft => {
                self.sprint_tap = true;
                self.keys.insert(key);
            }
            Key::KeyQ => self.throw_key(),
            Key::KeyR => self.open_interact(),
            Key::KeyV => self.open_wheel(),
            Key::KeyP => self.open_palette(),
            Key::KeyB | Key::KeyG | Key::KeyH | Key::KeyJ => self.build_key(key),
            Key::F2 => self.shot = true,
            Key::F7 => self.toggle_look_panel(),
            // 在搜索框里打字时 C 只是一个字母。
            Key::KeyC if !self.vui.ui.typing() => self.toggle_mode_key(),
            k => {
                self.keys.insert(k);
                if !self.vui.ui.open() {
                    self.slot = DIGITS.iter().position(|d| *d == k).or(self.slot);
                }
            }
        }
    }
}
