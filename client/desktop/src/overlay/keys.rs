//! 叠加界面的键盘：聊天输入、地图操作，以及 T、/、M、F1、F3、F6 这些快捷键。

use super::Overlay;
use mw_chat::{ChatKey, Submitted};
use winit::keyboard::KeyCode as Key;

/// 一次按键的去向。
pub enum Press {
    /// 叠加界面没用上，交给游戏。
    Pass,
    /// 用掉了。`submitted` 是聊天框提交出来的东西，由窗口循环交给命令执行。
    Used(Option<Submitted>),
}

fn chat_key(k: Key) -> Option<ChatKey> {
    Some(match k {
        Key::Enter | Key::NumpadEnter => ChatKey::Enter,
        Key::Escape => ChatKey::Escape,
        Key::Backspace => ChatKey::Backspace,
        Key::Delete => ChatKey::Delete,
        Key::ArrowLeft => ChatKey::Left,
        Key::ArrowRight => ChatKey::Right,
        Key::ArrowUp => ChatKey::Up,
        Key::ArrowDown => ChatKey::Down,
        Key::Home => ChatKey::Home,
        Key::End => ChatKey::End,
        Key::Tab => ChatKey::Tab,
        Key::PageUp => ChatKey::PageUp,
        Key::PageDown => ChatKey::PageDown,
        _ => return None,
    })
}

impl Overlay {
    /// 处理一次按下（含按住重复）。`text` 是这次按键产生的文字，`in_play` 表示当前在游玩
    /// （鼠标已捕获、没有物品界面）。
    pub fn key(&mut self, k: Key, text: Option<&str>, repeat: bool, in_play: bool) -> Press {
        if self.chat.is_open() {
            return match chat_key(k) {
                Some(ck) => {
                    let was_open = self.chat.is_open();
                    let out = self.chat.key(ck);
                    self.swallow |= was_open && !self.chat.is_open();
                    Press::Used(out)
                }
                None => {
                    if let Some(t) = text {
                        self.chat.text(t);
                    }
                    Press::Used(None)
                }
            };
        }
        if self.map.open {
            if !repeat {
                match k {
                    Key::KeyM | Key::Escape => {
                        self.map.open = false;
                        self.swallow = true;
                    }
                    Key::Space => self.map.recenter(),
                    _ => {}
                }
            }
            return Press::Used(None);
        }
        if !in_play || repeat {
            return Press::Pass;
        }
        match k {
            Key::KeyT | Key::Enter | Key::NumpadEnter => self.chat.open(""),
            Key::Slash | Key::NumpadDivide => self.chat.open("/"),
            Key::KeyM => self.map.open_at_player(),
            Key::F1 => self.shown = !self.shown,
            Key::F3 => self.debug = !self.debug,
            Key::F6 => self.probe_panel = !self.probe_panel,
            _ if text == Some("/") => self.chat.open("/"),
            _ => return Press::Pass,
        }
        Press::Used(None)
    }

    /// 输入法提交的文字。
    pub fn commit(&mut self, text: &str) {
        self.chat.text(text);
    }
}
