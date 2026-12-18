//! 界面与鼠标捕获的衔接：打开或关闭界面时释放、重新捕获鼠标，处理界面动作。

use super::Game;
use crate::{
    hud::{Action, Panel},
    storage,
};
use mw_ui::UiAction;
use std::time::Instant;
use winit::{event_loop::ActiveEventLoop, window::CursorGrabMode};

impl Game {
    pub(super) fn grab(&mut self, on: bool) {
        self.keys.clear();
        self.session.locked = if on && self.focused {
            let result = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
            if result.is_err() {
                self.session.tell("请点击窗口后重试");
            }
            result.is_ok()
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            false
        };
        self.window.set_cursor_visible(!self.session.locked);
    }

    pub(super) fn act(&mut self, events: &ActiveEventLoop, action: Action) {
        if action == Action::Quit {
            events.exit();
            return;
        }
        let panel = self.session.panel;
        if let Err(e) = self.session.apply(action) {
            self.session.tell(e);
        }
        if self.session.panel != panel {
            self.last = Instant::now();
            self.grab(self.session.panel == Panel::Play);
        }
    }

    pub(super) fn ui_action(&mut self, events: &ActiveEventLoop, action: UiAction) {
        match action {
            UiAction::Opened => self.grab(false),
            UiAction::Closed => {
                self.save_settings();
                self.last = Instant::now();
                if self.session.panel == Panel::Play {
                    self.grab(true);
                }
            }
            UiAction::SettingsChanged(_) => self.settings_dirty = true,
            UiAction::SaveGame => self.act(events, Action::Save),
            UiAction::QuitToTitle => {
                self.save_settings();
                self.act(events, Action::Open(Panel::Menu));
            }
            UiAction::ExitGame => {
                self.save_settings();
                events.exit();
            }
            UiAction::Drop(_) | UiAction::ApplyTag(_) => {}
        }
    }

    pub(super) fn save_settings(&mut self) {
        if std::mem::take(&mut self.settings_dirty) {
            let settings = self.ui.borrow().ui.settings.clone();
            if let Err(e) = storage::save_settings(&settings) {
                self.session.tell(e);
            }
        }
    }
}
