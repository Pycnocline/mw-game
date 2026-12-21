//! 查询栏的输入：点物品看配方、滚轮翻列表、搜索框打字。

use mw_items::ItemId;

use super::{DockMode, LookupDock};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::Data;

impl LookupDock {
    /// 处理一个事件。返回 `None` 表示查询栏不要它，交给下面的窗口；
    /// 返回 `Some` 表示已被查询栏吃掉。`rect` 是查询栏位置，`data` 的配方表已按范围过滤。
    /// `marks` 是收藏的物品标识，Shift 点或中键点物品格时改它。
    pub fn event(
        &mut self,
        rect: Rect,
        ev: &UiEvent,
        data: &Data,
        marks: &mut Vec<String>,
    ) -> Option<Vec<UiAction>> {
        let inside = rect.contains(self.pointer.0, self.pointer.1);
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                None
            }
            UiEvent::Char(c) if self.focus && !c.is_control() => {
                self.requery(|q| q.push(c));
                Some(vec![])
            }
            UiEvent::Key(Key::Backspace) if self.focus => {
                self.requery(|q| {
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
                let total = self.cache.order(data.items, &self.query, marks).len();
                let max = total
                    .div_ceil(Self::cols(rect))
                    .saturating_sub(Self::rows(rect));
                self.scroll = (self.scroll as i32 + d).clamp(0, max as i32) as usize;
                Some(vec![])
            }
            UiEvent::Press { button, shift } if inside => {
                let bookmark = shift || button == Button::Middle;
                if !(bookmark && self.toggle_mark(rect, data, marks)) {
                    self.press(rect, button, data, marks);
                }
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

    fn cell_at(&self, rect: Rect, data: &Data, marks: &[String]) -> Option<ItemId> {
        let (x, y) = self.pointer;
        self.cells(rect, data.items, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, id)| id)
    }

    /// 指针下有物品格时切换它的收藏状态。
    fn toggle_mark(&mut self, rect: Rect, data: &Data, marks: &mut Vec<String>) -> bool {
        let Some(id) = self.cell_at(rect, data, marks) else {
            return false;
        };
        let key = &data.items.get(id).key;
        match marks.iter().position(|k| k == key) {
            Some(i) => {
                marks.remove(i);
            }
            None => marks.push(key.clone()),
        }
        true
    }

    fn press(&mut self, rect: Rect, button: Button, data: &Data, marks: &[String]) {
        let (x, y) = self.pointer;
        self.focus = Self::search_box(rect).contains(x, y);
        if let Some(id) = self.cell_at(rect, data, marks) {
            // 左键看怎么做，右键看能用来做什么；流体页里只换筛选的物品。
            let mode = if self.mode == DockMode::Fluids {
                DockMode::Fluids
            } else if button == Button::Right {
                DockMode::UsedFor
            } else {
                DockMode::HowToMake
            };
            self.show(id, mode);
        } else if Self::tab(rect, 0).contains(x, y) {
            (self.mode, self.page) = (DockMode::HowToMake, 0);
        } else if Self::tab(rect, 1).contains(x, y) {
            (self.mode, self.page) = (DockMode::UsedFor, 0);
        } else if Self::tab(rect, 2).contains(x, y) {
            // 再点一次流体页签取消选中物品，回到全部流体配方。
            if self.mode == DockMode::Fluids {
                self.selected = None;
            }
            (self.mode, self.page) = (DockMode::Fluids, 0);
        } else if (self.selected.is_some() || self.mode == DockMode::Fluids)
            && button == Button::Left
        {
            // 点在卡片区：翻到下一条配方。
            self.page += 1;
        }
    }

    fn flip(&mut self) {
        self.mode = match self.mode {
            DockMode::HowToMake => DockMode::UsedFor,
            DockMode::UsedFor => DockMode::Fluids,
            DockMode::Fluids => DockMode::HowToMake,
        };
        self.page = 0;
    }
}
