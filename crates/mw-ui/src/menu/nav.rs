//! 暂停菜单与改键子页的键盘/手柄导航辅助。
#![forbid(unsafe_code)]

use super::{Menu, Page};
use crate::action::UiAction;
use crate::input::{Key, UiEvent};
use crate::keybinds::gamepad::NavDir;

impl Menu {
    pub(super) fn pad_binds_nav_event(&mut self, ev: &UiEvent) -> Option<Vec<UiAction>> {
        if self.pad_binds.listening.is_some() {
            return None;
        }
        match *ev {
            UiEvent::Key(Key::Up) => self.pad_binds.nav(NavDir::Up),
            UiEvent::Key(Key::Down) => self.pad_binds.nav(NavDir::Down),
            UiEvent::Key(Key::PrevPage) => self.pad_binds.prev_group(),
            UiEvent::Key(Key::NextPage) => self.pad_binds.next_group(),
            UiEvent::Key(Key::Enter) => {
                let (back, actions) = self.pad_binds.confirm(&mut self.settings);
                self.sounds.extend(self.pad_binds.take_sounds());
                if back {
                    self.page = Page::Settings;
                }
                return Some(actions);
            }
            _ => return None,
        }
        self.sounds.extend(self.pad_binds.take_sounds());
        Some(vec![])
    }

    /// 手柄改键页正在等新手柄键。
    pub fn listening_pad(&self) -> bool {
        self.page == Page::PadBinds && self.pad_binds.listening.is_some()
    }

    /// 把通用手柄按键绑给手柄改键页中正在等待的动作。
    pub fn bind_pad(&mut self, button: crate::keybinds::gamepad::PadButton) -> Vec<UiAction> {
        self.pad_binds.bind(button, &mut self.settings)
    }
}
