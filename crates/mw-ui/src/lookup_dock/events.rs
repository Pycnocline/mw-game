//! 查询栏的输入：点物品看配方、滚轮翻列表、搜索框打字。

use super::{DockMode, LookupDock, COLS};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::Data;

impl LookupDock {
    /// 处理一个事件。返回 `None` 表示查询栏不要它，交给下面的窗口；
    /// 返回 `Some` 表示已被查询栏吃掉。`rect` 是查询栏位置，`data` 的配方表已按范围过滤。
    pub fn event(&mut self, rect: Rect, ev: &UiEvent, data: &Data) -> Option<Vec<UiAction>> {
        let inside = rect.contains(self.pointer.0, self.pointer.1);
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                None
            }
            UiEvent::Char(c) if self.focus && !c.is_control() => {
                self.requery(data.items, |q| q.push(c));
                Some(vec![])
            }
            UiEvent::Key(Key::Backspace) if self.focus => {
                self.requery(data.items, |q| {
                    q.pop();
                });
                Some(vec![])
            }
            UiEvent::Key(Key::Escape | Key::Enter) if self.focus => {
                self.focus = false;
                Some(vec![])
            }
            UiEvent::Key(Key::Tab) if self.focus => {
                self.flip();
                Some(vec![])
            }
            UiEvent::Scroll(d) if inside => {
                let total = self.cached(data.items).len();
                let max = total.div_ceil(COLS).saturating_sub(Self::rows(rect));
                self.scroll = (self.scroll as i32 + d).clamp(0, max as i32) as usize;
                Some(vec![])
            }
            UiEvent::Press { button, .. } if inside => {
                self.press(rect, button, data);
                Some(vec![])
            }
            UiEvent::Press { .. } => {
                self.focus = false;
                None
            }
            UiEvent::Release { .. } | UiEvent::DoubleClick { .. } if inside => Some(vec![]),
            _ => None,
        }
    }

    fn press(&mut self, rect: Rect, button: Button, data: &Data) {
        let (x, y) = self.pointer;
        self.focus = Self::search_box(rect).contains(x, y);
        if let Some((_, id)) = self
            .cells(rect, data.items)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
        {
            // 左键看怎么做，右键看能用来做什么。
            let mode = if button == Button::Right {
                DockMode::UsedFor
            } else {
                DockMode::HowToMake
            };
            self.show(id, mode);
        } else if Self::tab(rect, 0).contains(x, y) {
            (self.mode, self.page) = (DockMode::HowToMake, 0);
        } else if Self::tab(rect, 1).contains(x, y) {
            (self.mode, self.page) = (DockMode::UsedFor, 0);
        } else if self.selected.is_some() && button == Button::Left {
            // 点在卡片区：翻到下一条配方。
            self.page += 1;
        }
    }

    fn flip(&mut self) {
        self.mode = match self.mode {
            DockMode::HowToMake => DockMode::UsedFor,
            DockMode::UsedFor => DockMode::HowToMake,
        };
        self.page = 0;
    }
}
