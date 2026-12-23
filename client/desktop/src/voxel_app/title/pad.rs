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

    /// 推进标题页的混音器冷却与设备重连计时。
    pub(super) fn tick_sfx(&mut self) {
        let now = Instant::now();
        let ms = now
            .saturating_duration_since(self.sfx_last)
            .as_millis()
            .min(100) as u32;
        self.sfx_last = now;
        self.shell.sfx.tick_ui(ms);
    }

    /// 把标题设置页的音量、失焦静音与输出设备切换实时应用到共享 `Sfx`。
    pub(super) fn sync_sfx_settings(&mut self, s: &mw_ui::Settings) {
        self.shell.sfx.apply_settings(s);
        if self.shell.sfx.current_device() != s.output_device.as_deref() {
            let res = self.shell.sfx.switch_device(s.output_device.as_deref());
            self.title.set_audio_notice(res.err());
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

    /// 获取标题窗口引用。
    pub(in crate::voxel_app) fn window(&self) -> &winit::window::Window {
        &self.shell.window
    }

    /// 取走标题界面本帧 egui 输入并追加代理合成事件。
    pub(super) fn take_egui_input(&mut self) -> egui::RawInput {
        let mut raw = self.shell.gui.take_egui_input(&self.shell.window);
        raw.events.extend(crate::agent::take_egui_events());
        raw
    }

    /// 绘制标题界面绘制命令并更新代理界面快照。
    pub(super) fn paint_list(&self, c: &egui::Context, list: &mw_ui::DrawList, scale: f32) {
        crate::agent::set_ui_snapshot(list, scale);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-title"));
        mw_uipaint::paint(
            &c.layer_painter(layer),
            list,
            scale,
            egui::Vec2::ZERO,
            &mw_uipaint::FlatIcons,
        );
    }

    /// 提交标题帧绘制，并顺带执行与回收代理截图。
    pub(super) fn draw_frame(
        &mut self,
        frame: &mw_scene::scene::Frame,
        ctx: &egui::Context,
        full: egui::FullOutput,
    ) -> Result<(), String> {
        let shot = crate::agent::take_shot_for_draw();
        let pre = shot.as_deref().map(crate::agent::stamp_shot);
        let draw_res = self.shell.gpu.draw(frame, ctx, full, shot.as_deref());
        for (path, result) in self.shell.gpu.take_shots() {
            let _ = crate::agent::finish_shot(&path, &result);
        }
        if let (Some(path), Some(pre)) = (shot.as_deref(), pre.as_ref()) {
            crate::agent::after_shot_draw(path, pre, &draw_res);
        }
        crate::agent::poll_shot_timeout();
        draw_res
    }
}
