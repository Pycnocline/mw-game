//! 聊天框状态：开关、输入行、记录和提交。

use crate::command::Command;
use crate::complete::{hints, Hint, Names};
use crate::input::InputLine;
use crate::log::{ChatLog, Kind};
use crate::parse::parse;

/// 调用方把平台按键翻译成这些抽象按键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKey {
    Enter,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Tab,
    PageUp,
    PageDown,
}

/// 提交一行的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum Submitted {
    Say(String),
    Command(Command),
    /// 命令写错了，文字可直接显示。
    Invalid(String),
}

#[derive(Default)]
pub struct Chat {
    pub log: ChatLog,
    pub line: InputLine,
    open: bool,
    /// 聊天框里向上滚过的条数。
    scroll: usize,
    /// 当前 Tab 补全的候选与位置。
    cycle: Option<(Vec<Hint>, usize)>,
    /// 为真时补全不列出需要作弊权限的命令。默认不限制。
    pub restrict_privileged: bool,
    /// 补全用的物品和方块名。
    pub names: Names,
}

impl Chat {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    /// 打开聊天框。按 `/` 打开时带上斜杠。
    pub fn open(&mut self, prefill: &str) {
        self.open = true;
        self.scroll = 0;
        self.cycle = None;
        self.line.clear();
        self.line.insert(prefill);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.line.clear();
        self.cycle = None;
    }

    /// 输入文字（来自键盘文本事件）。
    pub fn text(&mut self, s: &str) {
        if self.open {
            self.line.insert(s);
            self.cycle = None;
        }
    }

    pub fn say(&mut self, kind: Kind, text: impl Into<String>, now: f64) {
        self.log.push(kind, text, now);
    }

    /// 处理一个按键。回车提交时返回结果，并按类型写入记录。
    pub fn key(&mut self, key: ChatKey) -> Option<Submitted> {
        if !self.open {
            return None;
        }
        if key != ChatKey::Tab {
            self.cycle = None;
        }
        match key {
            ChatKey::Escape => self.close(),
            ChatKey::Enter => return self.submit(),
            ChatKey::Backspace => self.line.backspace(),
            ChatKey::Delete => self.line.delete(),
            ChatKey::Left => self.line.left(),
            ChatKey::Right => self.line.right(),
            ChatKey::Home => self.line.home(),
            ChatKey::End => self.line.end(),
            ChatKey::Up => self.line.older(),
            ChatKey::Down => self.line.newer(),
            ChatKey::PageUp => self.scroll = (self.scroll + 5).min(self.log.len()),
            ChatKey::PageDown => self.scroll = self.scroll.saturating_sub(5),
            ChatKey::Tab => self.complete(),
        }
        None
    }

    /// 现在该显示的候选，以及 Tab 选到了第几个。
    pub fn hints(&self) -> (Vec<Hint>, Option<usize>) {
        match &self.cycle {
            Some((list, at)) => (list.clone(), Some(*at)),
            None => (self.fresh_hints(), None),
        }
    }

    fn fresh_hints(&self) -> Vec<Hint> {
        hints(&self.line.text(), !self.restrict_privileged, &self.names)
    }

    fn complete(&mut self) {
        let (list, at) = match self.cycle.take() {
            Some((list, at)) => (list, at + 1),
            None => (self.fresh_hints(), 0),
        };
        if list.is_empty() {
            return;
        }
        let at = at % list.len();
        let mut chosen = list[at].line.clone();
        if list.len() == 1 {
            chosen.push(' ');
        }
        self.line.set(&chosen);
        self.cycle = Some((list, at));
    }

    fn submit(&mut self) -> Option<Submitted> {
        let text = self.line.take();
        let text = text.trim().to_string();
        if text.is_empty() {
            self.close();
            return None;
        }
        if text.starts_with('/') {
            return Some(match parse(&text) {
                Ok(c) => {
                    self.close();
                    Submitted::Command(c)
                }
                Err(e) => {
                    self.open = true;
                    self.line.set(&text);
                    self.cycle = None;
                    Submitted::Invalid(e)
                }
            });
        }
        self.close();
        Some(Submitted::Say(text))
    }
}
