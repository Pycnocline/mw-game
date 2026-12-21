//! 标题菜单的改键监听 forwarding 与手柄/键盘焦点步进逻辑。
#![forbid(unsafe_code)]

use super::{Title, TitleAction, CREDITS};
use crate::keybinds::gamepad::PadButton;

impl Title {
    /// 标题设置里的键盘按键页是否正在等待新键。
    pub fn listening_key(&self) -> bool {
        self.in_settings && self.menu.listening()
    }

    /// 把物理键名绑给标题设置键盘按键页里正在等待的动作。
    pub fn bind_key(&mut self, key: &str) -> Vec<TitleAction> {
        if !self.in_settings {
            return vec![];
        }
        self.menu
            .bind_key(key)
            .into_iter()
            .filter_map(|a| match a {
                crate::UiAction::SettingsChanged(s) => Some(TitleAction::SettingsChanged(s)),
                _ => None,
            })
            .collect()
    }

    /// 标题设置里的手柄改键页是否正在等待手柄按键。
    pub fn listening_pad(&self) -> bool {
        self.in_settings && self.menu.listening_pad()
    }

    /// 把手柄按键绑给标题设置手柄改键页里正在等待的动作。
    pub fn bind_pad(&mut self, button: PadButton) -> Vec<TitleAction> {
        if !self.in_settings {
            return vec![];
        }
        self.menu
            .bind_pad(button)
            .into_iter()
            .filter_map(|a| match a {
                crate::UiAction::SettingsChanged(s) => Some(TitleAction::SettingsChanged(s)),
                _ => None,
            })
            .collect()
    }

    pub(super) fn step_focus(&mut self, up: bool) {
        let count = CREDITS + 1;
        let step = if up { count - 1 } else { 1 };
        let mut i = self.focus.unwrap_or(if up { 0 } else { count - 1 });
        for _ in 0..count {
            i = (i + step) % count;
            if self.enabled(i) {
                self.focus = Some(i);
                break;
            }
        }
    }
}
