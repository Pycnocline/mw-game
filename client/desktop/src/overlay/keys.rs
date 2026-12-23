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
                    if ck == ChatKey::Enter && super::claims::is_claim_line(&self.chat.line.text())
                    {
                        let line = self.chat.line.take();
                        let line = line.trim().to_owned();
                        if self.net.is_none() {
                            self.claims.try_queue(&line);
                        } else {
                            self.claims.queue_remote(line);
                        }
                        self.chat.close();
                        self.swallow = true;
                        return Press::Used(None);
                    }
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
        if self.f3_down {
            match k {
                Key::KeyG => self.show_chunks = !self.show_chunks,
                Key::KeyB => self.show_hitbox = !self.show_hitbox,
                Key::KeyP => self.gpu_export.request(),
                Key::KeyJ => crate::global_light::flip(),
                Key::KeyI => self.pin.toggle(),
                Key::KeyV => self.peek.step(1),
                Key::KeyC => self.peek.step(-1),
                Key::KeyL => self.gen_test.next_lock(),
                Key::KeyK => self.gen_test.flip(),
                Key::KeyY => self.upscale_next = true,
                Key::KeyO => self.peek.overdraw(),
                // 联机的时间由服务端走，停不住。
                Key::KeyH if self.net.is_none() => self.time_hold.toggle(),
                Key::KeyN if self.net.is_none() => self.time_hold.step(),
                Key::F6 => self.debug_brief = !self.debug_brief,
                _ => return Press::Pass,
            }
            self.f3_combo = true;
            return Press::Used(None);
        }
        match k {
            Key::KeyT | Key::Enter | Key::NumpadEnter => self.chat.open(""),
            Key::Slash | Key::NumpadDivide => self.chat.open("/"),
            Key::KeyM => self.map.open_at_player(),
            Key::F1 => self.shown = !self.shown,
            Key::F3 => {
                self.f3_down = true;
                self.f3_combo = false;
            }
            Key::F5 => self.view = self.view.next(),
            Key::F6 => self.probe_panel = !self.probe_panel,
            Key::Tab if self.net.is_some() => self.show_players = true,
            _ if text == Some("/") => self.chat.open("/"),
            _ => return Press::Pass,
        }
        Press::Used(None)
    }

    /// 松开一个键。F3 单独按一下在松开时开关调试面板，按着 F3 用过组合键则不开关；Tab 松开收起玩家列表。
    pub fn key_up(&mut self, k: Key) {
        if k == Key::Tab {
            self.show_players = false;
        }
        if k == Key::F3 && std::mem::take(&mut self.f3_down) && !self.f3_combo {
            self.debug = !self.debug;
        }
    }

    /// 输入法提交的文字。
    pub fn commit(&mut self, text: &str) {
        self.chat.text(text);
    }
}
