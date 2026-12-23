//! 把手指接到游戏局上。

use super::{Act, Button};
use crate::voxel_app::Play;
use glam::Vec2;
use mw_ui::{Key as UiKey, UiEvent};
use std::time::Instant;
use winit::event::{MouseButton, Touch as Event, TouchPhase};

impl Play {
    /// 界面和叠加层开着时，手指当鼠标左键用；游玩中交给触屏操作。
    pub(in crate::voxel_app) fn touch_event(&mut self, event: Event) {
        self.touch.seen = true;
        let at = event.location;
        if self.vui.ui.open() || self.overlay.captures() || self.command.active() {
            self.touch.clear();
            self.cursor_moved(at);
            match event.phase {
                TouchPhase::Started => self.mouse_button(MouseButton::Left, true),
                TouchPhase::Moved => {}
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    self.mouse_button(MouseButton::Left, false);
                    // 正在打字时软键盘可能被收起过，点一下重新叫出来。
                    if self.ime {
                        self.window.set_ime_allowed(true);
                    }
                }
            }
            return;
        }
        if !self.locked {
            self.sync_cursor();
        }
        let k = self.window.scale_factor();
        let at = Vec2::new((at.x / k) as f32, (at.y / k) as f32);
        let now = Instant::now();
        let act = match event.phase {
            TouchPhase::Started => {
                let window = self.window.inner_size().to_logical::<f32>(k);
                let size = (window.width, window.height);
                let slots = self.slot_boxes(size);
                self.touch.down(event.id, at, size.into(), &slots, now)
            }
            TouchPhase::Moved => {
                self.touch.moved(event.id, at);
                None
            }
            TouchPhase::Ended => self.touch.up(event.id, now),
            TouchPhase::Cancelled => {
                self.touch.cancel(event.id);
                None
            }
        };
        match act {
            Some(Act::Use) => self.use_pressed = true,
            Some(Act::Slot(i)) => self.slot = Some(i),
            Some(Act::Press(Button::Bag)) => self.touch_key(UiKey::Inventory),
            Some(Act::Press(Button::Pause)) => self.touch_key(UiKey::Escape),
            Some(Act::Press(_)) | None => {}
        }
    }

    /// 按下界面键：开背包、暂停或关掉当前窗口。
    pub(in crate::voxel_app) fn touch_key(&mut self, key: UiKey) {
        self.touch.clear();
        self.pad_ui.push(UiEvent::Key(key));
    }

    /// 快捷栏各格在屏幕上的位置。
    fn slot_boxes(&self, size: (f32, f32)) -> Vec<(Vec2, f32)> {
        let k = mw_ui::effective_scale(self.vui.ui.ui.settings.gui_scale, size);
        mw_ui::hud::hotbar_rects((size.0 / k, size.1 / k))
            .into_iter()
            .map(|r| (Vec2::new(r.x, r.y) * k, r.w * k))
            .collect()
    }
}
