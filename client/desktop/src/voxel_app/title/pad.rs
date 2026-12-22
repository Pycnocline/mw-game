//! 标题菜单的键盘/鼠标改键拦截与手柄轮询分流。
#![forbid(unsafe_code)]

use super::TitleScene;
use crate::storage;
use crate::voxel_app::binds;
use mw_ui::{PadRoute, UiEvent};
use std::time::Instant;
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

impl TitleScene {
    /// 立刻把标题菜单中的设置写入磁盘，失败时更新底部提示。
    pub(super) fn save_title_settings(&mut self) {
        if let Some(note) = storage::save_settings(self.title.settings()).unwrap_or_else(Some) {
            self.notice = Some(note);
        }
    }

    /// 处理标题设置按键页上的导出导入。
    pub(super) fn serve_keymap_request(&mut self) {
        let Some(request) = self.title.take_keymap_request() else {
            return;
        };
        let export = self.title.export_keys();
        let title = &mut self.title;
        let (note, imported) =
            crate::voxel_app::keymap_file::serve(request, export, |t| title.import_keys(t));
        title.set_keymap_note(note);
        if imported {
            self.save_title_settings();
        }
    }

    /// 在交给 egui 前拦截改键监听期间的键盘与侧键输入，并更新提示模式。
    ///
    /// 返回 `true` 表示本次事件已被改键逻辑消费，不应再送入界面翻译器。
    pub(super) fn handle_rebind_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::Focused(false) => self.pad.reset(),
            WindowEvent::KeyboardInput { event, .. } => {
                self.pad.notify_keyboard_mouse();
                if let PhysicalKey::Code(raw) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    self.input.track(raw, down);
                    if self.title.listening_key() && raw != KeyCode::Escape {
                        if let Some(name) = self.input.capture(raw, down).filter(|_| !event.repeat)
                        {
                            self.title.bind_key(&name);
                            self.save_title_settings();
                        }
                        return true;
                    }
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                self.pad.notify_keyboard_mouse();
                let plain = matches!(
                    button,
                    MouseButton::Left | MouseButton::Right | MouseButton::Middle
                );
                if *state == ElementState::Pressed && !plain && self.title.listening_key() {
                    self.title.bind_key(&binds::mouse_name(*button));
                    self.save_title_settings();
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    /// 每帧轮询手柄：监听手柄改键时直接绑定并保存，否则转为界面导航事件。
    pub(super) fn poll_pad_events(&mut self) -> Vec<UiEvent> {
        let now = Instant::now();
        let dt = (now - self.pad_last).as_secs_f32().min(0.1);
        self.pad_last = now;
        let access = self.title.settings().accessibility.clone();
        let frame = self.pad.poll(&access, dt);
        match self.pad.route(&frame, dt, self.title.listening_pad(), true) {
            PadRoute::Bind(button) => {
                self.title.bind_pad(button);
                self.save_title_settings();
                Vec::new()
            }
            PadRoute::Ui(events) => events,
            PadRoute::Gameplay => Vec::new(),
        }
    }
}
