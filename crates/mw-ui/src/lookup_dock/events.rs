//! 查询栏的输入：点物品看配方、翻页、搜索框打字、书签。

use mw_items::{ItemId, ItemRegistry};

use super::{DockMode, LookupDock, Placement};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::recipe_window::Target;
use crate::ui_audio::UiSound;

impl LookupDock {
    /// 处理一个事件。返回 `None` 表示查询栏不要它，交给下面的窗口；
    /// 返回 `Some` 表示已被吃掉。`marks` 是收藏的物品标识，Shift 点或中键点物品格时改它。
    pub(crate) fn event(
        &mut self,
        place: Placement,
        ev: &UiEvent,
        reg: &ItemRegistry,
        marks: &mut Vec<String>,
    ) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        let inside = place.rect.contains(x, y) || place.mark.contains(x, y);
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
                self.push_sound(UiSound::Back);
                Some(vec![])
            }
            UiEvent::Scroll(d) if inside => {
                let pages = self.pages(place.rect, reg, marks);
                let before = self.page;
                self.turn(d.signum(), pages);
                if self.page != before {
                    self.push_sound(UiSound::Tick);
                }
                Some(vec![])
            }
            UiEvent::Press { button, shift } if inside => {
                let bookmark = shift || button == Button::Middle;
                if !(bookmark && self.toggle_mark(place, reg, marks)) {
                    self.press(place, button, reg, marks);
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

    fn cell_at(&self, place: Placement, reg: &ItemRegistry, marks: &[String]) -> Option<ItemId> {
        let (x, y) = self.pointer;
        self.cells(place.rect, reg, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, id)| id)
    }

    /// 指针下有物品格时切换它的收藏状态。
    fn toggle_mark(
        &mut self,
        place: Placement,
        reg: &ItemRegistry,
        marks: &mut Vec<String>,
    ) -> bool {
        let Some(id) = self.cell_at(place, reg, marks) else {
            return false;
        };
        let key = &reg.get(id).key;
        let added = match marks.iter().position(|k| k == key) {
            Some(i) => {
                marks.remove(i);
                false
            }
            None => {
                marks.push(key.clone());
                true
            }
        };
        self.push_sound(UiSound::Toggle(added));
        true
    }

    fn press(&mut self, place: Placement, button: Button, reg: &ItemRegistry, marks: &[String]) {
        let (x, y) = self.pointer;
        let rect = place.rect;
        let was_focus = self.focus;
        self.focus = Self::search_box(rect, place.mark).contains(x, y);
        let (prev, next) = Self::arrows(rect);
        if place.mark.contains(x, y) {
            self.only_marks = !self.only_marks;
            self.page = 0;
            self.push_sound(UiSound::Toggle(self.only_marks));
        } else if let Some(id) = self.cell_at(place, reg, marks) {
            // 左键看怎么做，右键看能用来做什么。
            let mode = if button == Button::Right {
                DockMode::UsedFor
            } else {
                DockMode::HowToMake
            };
            self.show(id, mode);
            self.push_sound(UiSound::Click);
        } else if prev.contains(x, y) {
            let pages = self.pages(rect, reg, marks);
            self.turn(-1, pages);
            self.push_sound(if pages > 1 {
                UiSound::Tab
            } else {
                UiSound::Denied
            });
        } else if next.contains(x, y) {
            let pages = self.pages(rect, reg, marks);
            self.turn(1, pages);
            self.push_sound(if pages > 1 {
                UiSound::Tab
            } else {
                UiSound::Denied
            });
        } else if Self::fluids_button(rect).contains(x, y) {
            self.window.open(Target::AllFluids);
            self.push_sound(UiSound::Click);
        } else if self.focus && !was_focus {
            self.push_sound(UiSound::Click);
        }
    }
}
