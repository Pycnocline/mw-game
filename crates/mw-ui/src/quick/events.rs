//! 弹出页的输入。

use super::{Mode, QuickScreen, WHEEL_PAGES, WHEEL_SLOTS};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};

/// 搜索框最多收多少个字。
const QUERY_MAX: usize = 24;

impl QuickScreen {
    fn close(id: Option<String>) -> Vec<UiAction> {
        let mut out = vec![UiAction::Closed];
        out.extend(id.map(UiAction::RunAction));
        out
    }

    /// 轮盘键松开：执行指着的那一格，没指着就只关掉。
    pub fn release_wheel(&mut self) -> Vec<UiAction> {
        let id = self
            .wheel_at()
            .and_then(|i| self.slot_entry(self.page * WHEEL_SLOTS + i))
            .map(|e| e.id.clone());
        Self::close(id)
    }

    /// 处理一次输入。轮盘改过摆法时返回的动作里带 [`UiAction::WheelChanged`]。
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = Some((x, y));
                if self.mode != Mode::Wheel {
                    let (start, rects) = self.list_rows();
                    if let Some(l) = rects.iter().position(|r| r.contains(x, y)) {
                        self.cursor = start + l;
                    }
                }
            }
            UiEvent::Key(Key::Escape) => return Self::close(None),
            _ if self.mode == Mode::Wheel => return self.wheel_event(ev),
            _ => return self.list_event(ev),
        }
        vec![]
    }

    fn wheel_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Scroll(d) => {
                let pages = WHEEL_PAGES as i32;
                self.page = (self.page as i32 + d.signum()).rem_euclid(pages) as usize;
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.drag = self.wheel_at().map(|i| self.page * WHEEL_SLOTS + i),
            UiEvent::Press {
                button: Button::Right,
                ..
            } => {
                if let Some(i) = self.wheel_at() {
                    self.mode = Mode::Assign(self.page * WHEEL_SLOTS + i);
                    self.title = crate::i18n::tr("key.wheel.assign");
                    self.entries.push(super::QuickEntry {
                        id: String::new(),
                        label: crate::i18n::tr("key.wheel.clear"),
                        hint: String::new(),
                    });
                    self.cursor = 0;
                }
            }
            UiEvent::Release {
                button: Button::Left,
            } => {
                let to = self.wheel_at().map(|i| self.page * WHEEL_SLOTS + i);
                match (self.drag.take(), to) {
                    (Some(a), Some(b)) if a == b => return self.release_wheel(),
                    (Some(a), Some(b)) => {
                        self.slots.swap(a, b);
                        return vec![UiAction::WheelChanged(self.slots.clone())];
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        vec![]
    }

    /// 选中列表里第 `i` 项。
    fn choose(&mut self, i: usize) -> Vec<UiAction> {
        let Some(id) = self.matches().get(i).map(|e| e.id.clone()) else {
            return vec![];
        };
        match self.mode {
            Mode::Assign(slot) => {
                self.slots[slot] = id;
                let mut out = vec![UiAction::WheelChanged(self.slots.clone())];
                out.extend(Self::close(None));
                out
            }
            _ => Self::close(Some(id)),
        }
    }

    fn list_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let count = self.matches().len();
        match *ev {
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (start, rects) = self.list_rows();
                let at = self.pointer.unwrap_or_default();
                if let Some(l) = rects.iter().position(|r| r.contains(at.0, at.1)) {
                    return self.choose(start + l);
                }
            }
            UiEvent::Char(c) if self.typing() && !c.is_control() => {
                if self.query.chars().count() < QUERY_MAX {
                    self.query.push(c);
                    self.cursor = 0;
                }
            }
            UiEvent::Key(Key::Backspace) => {
                self.query.pop();
                self.cursor = 0;
            }
            UiEvent::Key(Key::Number(n)) if self.mode == Mode::Menu => {
                return self.choose(usize::from(n).wrapping_sub(1));
            }
            UiEvent::Key(Key::Up) => self.cursor = self.cursor.saturating_sub(1),
            UiEvent::Key(Key::Down) => self.cursor = (self.cursor + 1).min(count.saturating_sub(1)),
            UiEvent::Scroll(d) => {
                let next = self.cursor as i32 + d.signum();
                self.cursor = next.clamp(0, count.saturating_sub(1) as i32) as usize;
            }
            UiEvent::Key(Key::Enter) => return self.choose(self.cursor),
            _ => {}
        }
        vec![]
    }
}
