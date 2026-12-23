//! 全屏地图上的鼠标点击：左键点停靠点传送，右键加路标。

use super::super::{status, Play};
use mw_ui::i18n::{tr, tr_args};
use winit::event::MouseButton;

impl Play {
    /// 聊天或地图打开时的鼠标点击。
    pub(in crate::voxel_app) fn overlay_click(&mut self, button: MouseButton, down: bool) {
        if !(down && self.overlay.map.open) {
            return;
        }
        let size = self.window.inner_size();
        let k = self.window.scale_factor() as f32;
        let screen = (size.width as f32 / k, size.height as f32 / k);
        let info = status::hud_info(&self.game, &self.vui.ui, None, ("", 0., None));
        match button {
            MouseButton::Left => {
                let Some(dock) = self.overlay.dock_at_hover(screen, info.pos.as_vec3()) else {
                    return;
                };
                // 联机：传送由服务端做，结果从聊天栏回来。
                if let Some(session) = self.net.as_ref() {
                    session.send_server_command(format!("/dock {}", dock.number));
                    self.overlay.map.open = false;
                    self.left_down = false;
                    return;
                }
                let name = tr(dock.name_key);
                let key = if self.game.visit_dock(&dock, info.creative) {
                    self.overlay.map.open = false;
                    self.left_down = false;
                    "desk.map.dock_arrived"
                } else {
                    "desk.map.dock_refused"
                };
                self.push_notice(tr_args(key, &[("name", &name)]));
            }
            MouseButton::Right => {
                if let Some(note) = self.overlay.waypoint_at_hover(screen, &info) {
                    self.push_notice(note);
                }
            }
            _ => {}
        }
    }

    /// 地图开着时取一遍停靠点。每帧调用。
    pub(in crate::voxel_app) fn refresh_docks(&mut self) {
        self.overlay.docks = if self.overlay.map.open {
            self.game.docks()
        } else {
            Vec::new()
        };
    }
}
