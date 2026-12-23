//! 暂停菜单与按键页之间的转发：输入、改键监听、方案导出导入。
#![forbid(unsafe_code)]

use super::{Menu, Page};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::keybinds::KeyBinds;
use crate::keys_page::KeymapRequest;

impl Menu {
    /// 按键页正在等新键。窗口层此时应把下一个物理键交给 `bind_key`，而不是当作游戏输入。
    pub fn listening(&self) -> bool {
        self.page == Page::Keys && self.keys.listening.is_some()
    }

    /// 按键页的搜索框正在接收文字。
    pub fn typing(&self) -> bool {
        self.page == Page::Keys && self.keys.typing()
    }

    /// 把键名（`KeyE`、`Ctrl+KeyG` 这类）绑给正在等待的动作。
    pub fn bind_key(&mut self, key: &str) -> Vec<UiAction> {
        self.keys.bind(key, &mut self.settings)
    }

    /// 取走页面上刚点的导出或导入请求。
    pub fn take_keymap_request(&mut self) -> Option<KeymapRequest> {
        self.keys.request.take()
    }

    /// 在页面底部显示导出导入的结果。
    pub fn set_keymap_note(&mut self, note: String) {
        self.keys.note = note;
    }

    /// 当前方案的文本，用于写文件。
    pub fn export_keys(&self) -> String {
        serde_json::to_string_pretty(&self.settings.keys).unwrap_or_default()
    }

    /// 换上读进来的方案；文本不对时原样不动并返回 `false`。
    pub fn import_keys(&mut self, text: &str) -> bool {
        // 没有 `overrides` 字段的文件不是按键方案，免得读错文件把键位清空。
        let is_scheme = serde_json::from_str::<serde_json::Value>(text)
            .is_ok_and(|v| v.get("overrides").is_some_and(serde_json::Value::is_object));
        let Ok(read) = serde_json::from_str::<KeyBinds>(text) else {
            return false;
        };
        if is_scheme {
            let overrides = read.keymap().overrides().clone();
            self.settings.keys.keymap_mut().set_overrides(overrides);
        }
        is_scheme
    }

    pub(super) fn keys_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let before = self.settings.keys.clone();
        let before_tab = self.keys.tab;
        let before_conflicts = self.keys.only_conflicts;
        let before_listen = self.keys.listening.clone();
        let listening = before_listen.is_some();
        let mut back = false;
        let mut cancelled = false;
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => {
                cancelled = self.keys.cancel();
                back = !cancelled;
            }
            UiEvent::Press { button, .. } if listening => {
                self.keys.mouse(button, &mut self.settings);
            }
            _ if listening => {}
            UiEvent::Press {
                button: Button::Left,
                ..
            } => back = self.keys.click(self.size, self.pointer, &mut self.settings),
            UiEvent::Scroll(d) => self.keys.scroll_by(self.size, d, &self.settings),
            UiEvent::Char(c) => self.keys.type_char(c),
            UiEvent::Key(Key::Backspace) => self.keys.backspace(),
            UiEvent::Key(Key::Up) => self.keys.nav(self.size, NavDir::Up, &self.settings),
            UiEvent::Key(Key::Down) => self.keys.nav(self.size, NavDir::Down, &self.settings),
            UiEvent::Key(Key::PrevPage) => self.keys.step_tab(-1, &self.settings),
            UiEvent::Key(Key::NextPage) => self.keys.step_tab(1, &self.settings),
            UiEvent::Key(Key::Enter) => back = self.keys.confirm(&mut self.settings),
            _ => {}
        }
        if back {
            self.sounds.push(crate::ui_audio::UiSound::Back);
            self.page = Page::Settings;
        } else if cancelled {
            self.sounds.push(crate::ui_audio::UiSound::Back);
        } else if self.keys.tab != before_tab {
            self.sounds.push(crate::ui_audio::UiSound::Tab);
        } else if self.keys.only_conflicts != before_conflicts {
            self.sounds
                .push(crate::ui_audio::UiSound::Toggle(self.keys.only_conflicts));
        } else if self.settings.keys != before
            || (self.keys.listening.is_some() && self.keys.listening != before_listen)
            || self.keys.request.is_some()
        {
            self.sounds.push(crate::ui_audio::UiSound::Click);
        }
        if self.settings.keys == before {
            vec![]
        } else {
            vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))]
        }
    }
}
