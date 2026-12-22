//! 按键页的点击、滚动、搜索输入、焦点移动与改键。

use super::board::{cap_rect, caps};
use super::layout::BUTTONS;
use super::{KeymapRequest, KeysPage};
use crate::action::UiAction;
use crate::input::Button;
use crate::keybinds::gamepad::NavDir;
use crate::keybinds::key_label;
use crate::settings::Settings;

/// 搜索框最多收多少个字。
const SEARCH_MAX: usize = 24;

impl KeysPage {
    /// 点击。返回 `true` 表示点了“返回”。
    pub fn click(&mut self, size: (f32, f32), at: (f32, f32), s: &mut Settings) -> bool {
        let g = Self::geometry(size);
        let hit = |r: crate::draw::Rect| r.contains(at.0, at.1);
        self.focus = None;
        self.note.clear();
        self.listening = None;
        self.search_focus = hit(g.search);
        if hit(g.conflicts) {
            self.only_conflicts = !self.only_conflicts;
            self.scroll = 0;
        }
        for (i, tab) in self.tabs(s).into_iter().enumerate() {
            if hit(Self::tab_rect(&g, i)) {
                self.set_tab(tab);
            }
        }
        if let Some((area, unit)) = g.board {
            if let Some(c) = caps().find(|c| hit(cap_rect(area, unit, *c))) {
                self.key_filter = (self.key_filter != Some(c.3)).then_some(c.3);
                self.scroll = 0;
            }
        }
        let rows = self.rows(s);
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        let line = (0..g.visible).find(|&l| hit(Self::row_rects(&g, l)[0]));
        if let Some((l, id)) = line.and_then(|l| Some((l, rows.get(start + l)?.id.clone()))) {
            let [_, _, reset, unbind] = Self::row_rects(&g, l);
            if hit(reset) {
                s.keys.keymap_mut().reset(&id);
            } else if hit(unbind) {
                s.keys.keymap_mut().unbind(&id);
            } else {
                self.listening = Some(id);
            }
        }
        match (0..BUTTONS).find(|&i| hit(g.buttons[i])) {
            Some(i) => self.press_button(i, s),
            None => false,
        }
    }

    fn press_button(&mut self, i: usize, s: &mut Settings) -> bool {
        match i {
            0 => {
                s.keys.reset();
                self.note = crate::i18n::tr("key.page.reset_done");
            }
            1 => self.request = Some(KeymapRequest::Export),
            2 => self.request = Some(KeymapRequest::Import),
            _ => return true,
        }
        false
    }

    /// 滚轮。
    pub fn scroll_by(&mut self, size: (f32, f32), delta: i32, s: &Settings) {
        let max = self
            .rows(s)
            .len()
            .saturating_sub(Self::geometry(size).visible);
        let at = self.scroll.min(max) as i32 + delta.signum() * 3;
        self.scroll = at.clamp(0, max as i32) as usize;
    }

    /// 搜索框收到一个字。
    pub fn type_char(&mut self, c: char) {
        if self.search_focus && !c.is_control() && self.search.chars().count() < SEARCH_MAX {
            self.search.push(c);
            self.scroll = 0;
        }
    }

    /// 搜索框退格。
    pub fn backspace(&mut self) {
        if self.search_focus {
            self.search.pop();
            self.scroll = 0;
        }
    }

    /// 切换到前一个（`step` 为负）或后一个场景页签。
    pub fn step_tab(&mut self, step: i32, s: &Settings) {
        let tabs = self.tabs(s);
        let cur = tabs.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        let next = (cur + step).rem_euclid(tabs.len() as i32) as usize;
        self.set_tab(tabs[next]);
        self.focus = Some(0);
    }

    /// 用方向键或手柄移动焦点。
    pub fn nav(&mut self, size: (f32, f32), dir: NavDir, s: &Settings) {
        let rows = self.rows(s).len();
        let total = rows + BUTTONS;
        let next = match (self.focus, dir) {
            (None, _) => 0,
            (Some(i), NavDir::Up) => (i + total - 1) % total,
            (Some(i), NavDir::Down) => (i + 1) % total,
            (Some(i), _) => i.min(total - 1),
        };
        self.focus = Some(next);
        let visible = Self::geometry(size).visible;
        if next < rows {
            self.scroll = self.scroll.clamp(next.saturating_sub(visible - 1), next);
        }
    }

    /// 确认焦点所在的行或按钮。返回 `true` 表示点了“返回”。
    pub fn confirm(&mut self, s: &mut Settings) -> bool {
        let Some(i) = self.focus else {
            return false;
        };
        let rows = self.rows(s);
        match rows.get(i).map(|a| a.id.clone()) {
            Some(id) => {
                self.listening = Some(id);
                false
            }
            None => self.press_button(i - rows.len(), s),
        }
    }

    /// 等新键时点了鼠标键：把这个鼠标键绑上去。
    pub fn mouse(&mut self, button: Button, s: &mut Settings) -> Vec<UiAction> {
        let name = match button {
            Button::Left => "MouseLeft",
            Button::Right => "MouseRight",
            Button::Middle => "MouseMiddle",
        };
        self.bind(name, s)
    }

    /// 等新键时收到一个键或组合键。Esc 取消，Delete 和退格解绑。
    pub fn bind(&mut self, chord: &str, s: &mut Settings) -> Vec<UiAction> {
        let Some(id) = self.listening.take() else {
            return vec![];
        };
        if chord == "Escape" {
            return vec![];
        }
        let map = s.keys.keymap_mut();
        let name = map
            .action(&id)
            .map_or_else(String::new, |a| crate::i18n::tr(&a.name));
        if matches!(chord, "Delete" | "Backspace") {
            map.unbind(&id);
            self.note = crate::i18n::tr_args("key.page.unbound", &[("name", &name)]);
        } else {
            map.bind(&id, chord);
            let key = key_label(chord);
            self.note = match map.conflicts(&id).first() {
                Some(o) => {
                    let other = crate::i18n::tr(&o.name);
                    let args = [("key", key.as_str()), ("other", other.as_str())];
                    crate::i18n::tr_args("key.page.bound_clash", &args)
                }
                None => {
                    let args = [("name", name.as_str()), ("key", key.as_str())];
                    crate::i18n::tr_args("key.page.bound", &args)
                }
            };
        }
        vec![UiAction::SettingsChanged(Box::new(s.clone()))]
    }
}
