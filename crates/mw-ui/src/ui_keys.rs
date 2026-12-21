//! 按键页与窗口层之间的接口：改键监听、搜索打字、方案导出导入。
#![forbid(unsafe_code)]

use crate::action::UiAction;
use crate::keys_page::KeymapRequest;
use crate::menu::Menu;
use crate::ui::{Screen, Ui};

impl Ui {
    fn keys_menu(&mut self) -> Option<&mut Menu> {
        match &mut self.screen {
            Screen::Menu(m) => Some(m),
            _ => None,
        }
    }

    /// 按键设置页正在等新键。窗口层此时应把物理键名交给 `bind_key`。
    pub fn listening_key(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.listening())
    }

    /// 按键页的搜索框正在接收文字。
    pub fn keys_typing(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.typing())
    }

    /// 把键名绑给按键页里正在等待的动作，并同步设置。
    pub fn bind_key(&mut self, key: &str) -> Vec<UiAction> {
        let Some(m) = self.keys_menu() else {
            return vec![];
        };
        let actions = m.bind_key(key);
        self.settings = m.settings.clone();
        actions
    }

    /// 取走按键页上刚点的导出或导入请求。
    pub fn take_keymap_request(&mut self) -> Option<KeymapRequest> {
        self.keys_menu()?.take_keymap_request()
    }

    /// 当前按键方案的文本。
    pub fn export_keys(&mut self) -> String {
        self.keys_menu()
            .map(|m| m.export_keys())
            .unwrap_or_default()
    }

    /// 换上读进来的方案并同步设置；文本不对时返回 `false`。
    pub fn import_keys(&mut self, text: &str) -> bool {
        let Some(m) = self.keys_menu() else {
            return false;
        };
        let ok = m.import_keys(text);
        self.settings = m.settings.clone();
        ok
    }

    /// 在按键页底部显示一句话。
    pub fn set_keymap_note(&mut self, note: String) {
        if let Some(m) = self.keys_menu() {
            m.set_keymap_note(note);
        }
    }
}
