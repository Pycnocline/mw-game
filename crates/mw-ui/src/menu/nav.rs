//! 暂停菜单与改键子页的键盘/手柄导航辅助。
#![forbid(unsafe_code)]

use super::{Menu, Page};
use crate::action::UiAction;
use crate::input::{Key, UiEvent};
use crate::keybinds::gamepad::NavDir;

impl Menu {
    pub(super) fn keys_nav_event(&mut self, ev: &UiEvent) -> Option<Vec<UiAction>> {
        if self.keys.listening.is_some() {
            return None;
        }
        match *ev {
            UiEvent::Key(Key::Up) => self.keys.nav(NavDir::Up),
            UiEvent::Key(Key::Down) => self.keys.nav(NavDir::Down),
            UiEvent::Key(Key::PrevPage) => self.keys.prev_group(),
            UiEvent::Key(Key::NextPage) => self.keys.next_group(),
            UiEvent::Key(Key::Enter) => {
                let (back, actions) = self.keys.confirm(&mut self.settings);
                if back {
                    self.page = Page::Settings;
                }
                return Some(actions);
            }
            _ => return None,
        }
        Some(vec![])
    }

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
                if back {
                    self.page = Page::Settings;
                }
                return Some(actions);
            }
            _ => return None,
        }
        Some(vec![])
    }
}
