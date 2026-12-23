//! 背包界面的手柄/键盘格子焦点导航与确认操作。
#![forbid(unsafe_code)]

use super::InventoryScreen;
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::pad_nav::move_rect_focus;
use crate::slots::Region;
use crate::ui_audio::UiSound;
use crate::Data;
use mw_items::PlayerInv;

impl InventoryScreen {
    /// 取出并清空背包界面产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 处理方向移动与确认键（`Enter` 左键点击、`Tab` 快捷移动）；未消费时返回 `None`。
    pub(super) fn nav_event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        if let Some(dir) = match *ev {
            UiEvent::Key(Key::Up) => Some(NavDir::Up),
            UiEvent::Key(Key::Down) => Some(NavDir::Down),
            UiEvent::Key(Key::Left) => Some(NavDir::Left),
            UiEvent::Key(Key::Right) => Some(NavDir::Right),
            _ => None,
        } {
            let rects: Vec<Rect> = self.panel.slots.iter().map(|(r, _)| *r).collect();
            let fallback = self
                .panel
                .slots
                .iter()
                .position(|(_, t)| t.region == Region::Player && t.index == player.selected)
                .unwrap_or(0);
            let before = self.focus;
            self.focus = move_rect_focus(&rects, self.focus, dir, fallback);
            if self.focus.is_some() && self.focus != before {
                self.sounds.push(UiSound::Tick);
            }
            if let Some((r, _)) = self.focus.and_then(|i| self.panel.slots.get(i)) {
                self.panel.pointer = (r.x + r.w * 0.5, r.y + r.h * 0.5);
            }
            return Some(vec![]);
        }
        if matches!(ev, UiEvent::Key(Key::Enter | Key::Tab)) && self.focus.is_some() {
            let shift = matches!(ev, UiEvent::Key(Key::Tab));
            let mut out = self.event(
                &UiEvent::Press {
                    button: Button::Left,
                    shift,
                },
                data,
                player,
            );
            out.extend(self.event(
                &UiEvent::Release {
                    button: Button::Left,
                },
                data,
                player,
            ));
            return Some(out);
        }
        None
    }
}
