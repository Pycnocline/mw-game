//! 设置里的“按键”页：点一行后按下新键，Esc 取消；冲突的键与原键互换。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, UiEvent};
use crate::keybinds::{group_label, key_label, ACTIONS, GROUPS};
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::{button, panel};

const WIDTH: f32 = 340.0;
const ROW: f32 = 20.0;
const GAP: f32 = 2.0;

/// 面板固定高度按最长的一组算：9 个动作加“分组”“恢复默认”“返回”。
const ROWS: usize = 12;

#[derive(Debug, Default)]
pub struct KeysPage {
    /// 当前显示的分组，`GROUPS` 的下标。
    pub group: usize,
    /// 正在等待新键的动作（`ACTIONS` 下标）。
    pub listening: Option<usize>,
    /// 最近一次改键的提示。
    pub note: String,
    /// 是否展示全局配方查询按键（仅在配方查询面板启用时显示）。
    pub show_recipes: bool,
}

impl KeysPage {
    fn column(size: (f32, f32)) -> Rect {
        let h = ROWS as f32 * (ROW + GAP) + 72.0;
        Rect::new(
            ((size.0 - WIDTH) / 2.0).floor(),
            ((size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        )
    }

    fn row(size: (f32, f32), i: usize) -> Rect {
        let c = Self::column(size);
        Rect::new(
            c.x + PAD,
            c.y + 34.0 + i as f32 * (ROW + GAP),
            c.w - 2.0 * PAD,
            ROW,
        )
    }

    /// 本组的动作在 `ACTIONS` 里的下标。
    fn members(&self) -> Vec<usize> {
        (0..ACTIONS.len())
            .filter(|&i| {
                ACTIONS[i].0.group() == self.group
                    && (self.show_recipes || ACTIONS[i].0 != crate::keybinds::Action::Recipes)
            })
            .collect()
    }

    /// 点击；返回 `Some(true)` 表示点了“返回”，点在行外返回 `None`。
    pub fn click(&mut self, size: (f32, f32), at: (f32, f32), s: &mut Settings) -> Option<bool> {
        let hit = (0..ROWS).find(|&i| Self::row(size, i).contains(at.0, at.1))?;
        self.note.clear();
        let n = self.members().len();
        match hit {
            i if i < n => self.listening = Some(self.members()[i]),
            i if i == n => {
                self.group = (self.group + 1) % GROUPS.len();
                self.listening = None;
            }
            i if i == n + 1 => {
                s.keys.reset();
                self.listening = None;
                self.note = crate::i18n::tr("key.page.reset_done");
            }
            i if i == n + 2 => {
                self.listening = None;
                return Some(true);
            }
            _ => {}
        }
        Some(false)
    }

    /// 等待新键时点了鼠标键：把这个鼠标键绑上去。
    pub fn mouse(&mut self, button: Button, s: &mut Settings) -> Vec<UiAction> {
        let name = match button {
            Button::Left => "MouseLeft",
            Button::Right => "MouseRight",
            Button::Middle => "MouseMiddle",
        };
        self.bind(name, s)
    }

    /// 等待新键时收到一个键。Esc 取消。
    pub fn bind(&mut self, key: &str, s: &mut Settings) -> Vec<UiAction> {
        let Some(i) = self.listening.take() else {
            return vec![];
        };
        if key == "Escape" {
            return vec![];
        }
        let (action, name_key, _) = ACTIONS[i];
        let key_txt = key_label(key);
        self.note = match s.keys.rebind(action, key) {
            Some(o) => {
                let other = ACTIONS
                    .iter()
                    .find(|a| a.0 == o)
                    .map_or(String::new(), |a| crate::i18n::tr(a.1));
                crate::i18n::tr_args("key.page.swap", &[("key", &key_txt), ("other", &other)])
            }
            None => {
                let name = crate::i18n::tr(name_key);
                crate::i18n::tr_args("key.page.bound", &[("name", &name), ("key", &key_txt)])
            }
        };
        vec![UiAction::SettingsChanged(s.clone())]
    }

    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let group = group_label(self.group);
        panel(
            out,
            Self::column(size),
            &crate::i18n::tr_args("key.page.title", &[("group", &group)]),
        );
        let members = self.members();
        for (row, &i) in members.iter().enumerate() {
            let (action, label_key, _) = ACTIONS[i];
            let r = Self::row(size, row);
            if r.contains(pointer.0, pointer.1) || self.listening == Some(i) {
                out.fill(r, SLOT_HOVER);
            }
            let label = crate::i18n::tr(label_key);
            out.text(r.x + 6.0, r.y + 4.0, &label, TEXT_SIZE, TEXT, Align::Left);
            let shown = if self.listening == Some(i) {
                crate::i18n::tr("key.page.listen")
            } else {
                key_label(s.keys.key(action))
            };
            out.text(
                r.right() - 6.0,
                r.y + 4.0,
                shown,
                TEXT_SIZE,
                ACCENT,
                Align::Right,
            );
        }
        let n = members.len();
        let next = group_label((self.group + 1) % GROUPS.len());
        let hover = |i| Self::row(size, i).contains(pointer.0, pointer.1);
        button(
            out,
            Self::row(size, n),
            &crate::i18n::tr_args("key.page.next_group", &[("group", &next)]),
            hover(n),
            true,
        );
        button(
            out,
            Self::row(size, n + 1),
            &crate::i18n::tr("key.page.reset"),
            hover(n + 1),
            true,
        );
        button(
            out,
            Self::row(size, n + 2),
            &crate::i18n::tr("key.page.back"),
            hover(n + 2),
            true,
        );
        if !self.note.is_empty() {
            let c = Self::column(size);
            out.text(
                c.x + c.w / 2.0,
                c.bottom() - 18.0,
                &self.note,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Center,
            );
        }
    }
}

/// 页面里是否应把这次输入当作点击处理。
pub fn is_left_press(ev: &UiEvent) -> bool {
    matches!(
        ev,
        UiEvent::Press {
            button: Button::Left,
            ..
        }
    )
}
