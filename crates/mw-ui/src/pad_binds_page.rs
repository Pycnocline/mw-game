//! 设置里的“手柄按键”页：点一行后按下手柄按键，Esc 取消；冲突按键自动互换。
#![forbid(unsafe_code)]

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::keybinds::gamepad::{NavDir, PadButton};
use crate::keybinds::{Action, ACTIONS};
use crate::settings::Settings;
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{button, draw_focus_ring, panel};

const WIDTH: f32 = 340.0;
const ROW: f32 = 20.0;
const GAP: f32 = 2.0;
/// 面板高度按最长一组算：最多 9 个动作加“分组”“恢复默认”“返回”。
const ROWS: usize = 12;

/// 手柄改键页分组名称。
pub const PAD_GROUPS: [&str; 2] = ["ui.pad.group.common", "ui.pad.group.ui"];

/// 支持在手柄改键页中重新绑定的动作列表：`(动作, 分组下标)`。
pub const PAD_ACTIONS: [(Action, usize); 17] = [
    (Action::Jump, 0),
    (Action::Sneak, 0),
    (Action::Sprint, 0),
    (Action::Attack, 0),
    (Action::Use, 0),
    (Action::PickBlock, 0),
    (Action::SwapHands, 0),
    (Action::Drop, 0),
    (Action::ToggleMode, 0),
    (Action::Inventory, 1),
    (Action::Recipes, 1),
    (Action::Chat, 1),
    (Action::Command, 1),
    (Action::Map, 1),
    (Action::HideHud, 1),
    (Action::DebugInfo, 1),
    (Action::Screenshot, 1),
];

fn action_name(action: Action) -> String {
    ACTIONS
        .iter()
        .find(|entry| entry.0 == action)
        .map_or_else(String::new, |entry| crate::i18n::tr(entry.1))
}

/// 手柄按键设置页状态。
#[derive(Debug, Default)]
pub struct PadBindsPage {
    /// 当前显示的分组下标（对应 [`PAD_GROUPS`]）。
    pub group: usize,
    /// 正在等待手柄按键的动作下标（对应 [`PAD_ACTIONS`]）。
    pub listening: Option<usize>,
    /// 最近一次改键结果的中文提示。
    pub note: String,
    /// 当前焦点行下标（`0..members.len() + 3`）。
    pub focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl PadBindsPage {
    /// 取出并清空待播放的手柄按键页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    fn column(size: (f32, f32)) -> Rect {
        let w = WIDTH.min((size.0 - 16.0).max(200.0));
        let h = (ROWS as f32 * (ROW + GAP) + 72.0).min(size.1.max(160.0));
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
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

    fn members(&self) -> Vec<usize> {
        (0..PAD_ACTIONS.len())
            .filter(|&i| PAD_ACTIONS[i].1 == self.group)
            .collect()
    }

    /// 取消当前等待绑定的状态。
    pub fn cancel(&mut self) {
        self.listening = None;
    }

    /// 处理一次左键点击；返回 `Some(true)` 表示点了“返回”，点在行外返回 `None`。
    pub fn click(&mut self, size: (f32, f32), at: (f32, f32), s: &mut Settings) -> Option<bool> {
        let hit = (0..ROWS).find(|&i| Self::row(size, i).contains(at.0, at.1))?;
        self.focus = None;
        self.activate(hit, s)
    }

    fn activate(&mut self, hit: usize, s: &mut Settings) -> Option<bool> {
        self.note.clear();
        let members = self.members();
        let n = members.len();
        match hit {
            i if i < n => {
                self.listening = Some(members[i]);
                self.sounds.push(UiSound::Click);
            }
            i if i == n => self.next_group(),
            i if i == n + 1 => {
                s.pad_binds.reset();
                self.listening = None;
                self.note = crate::i18n::tr("ui.pad.reset_done");
                self.sounds.push(UiSound::Click);
            }
            i if i == n + 2 => {
                self.listening = None;
                self.sounds.push(UiSound::Back);
                return Some(true);
            }
            _ => return None,
        }
        Some(false)
    }

    /// 切换到上一分组。
    pub fn prev_group(&mut self) {
        self.group = (self.group + PAD_GROUPS.len() - 1) % PAD_GROUPS.len();
        self.listening = None;
        self.focus = Some(0);
        self.sounds.push(UiSound::Tab);
    }

    /// 切换到下一分组。
    pub fn next_group(&mut self) {
        self.group = (self.group + 1) % PAD_GROUPS.len();
        self.listening = None;
        self.focus = Some(0);
        self.sounds.push(UiSound::Tab);
    }

    /// 用方向键或手柄移动行焦点。
    pub fn nav(&mut self, dir: NavDir) {
        let total = self.members().len() + 3;
        if total == 0 {
            self.focus = None;
            return;
        }
        let cur = self.focus.map_or(0, |i| i.min(total - 1));
        self.focus = Some(match dir {
            NavDir::Up if self.focus.is_some() => (cur + total - 1) % total,
            NavDir::Down if self.focus.is_some() => (cur + 1) % total,
            _ => cur,
        });
    }

    /// 确认当前焦点行；返回 `(是否返回上一页, 产生的动作)`。
    pub fn confirm(&mut self, s: &mut Settings) -> (bool, Vec<UiAction>) {
        let Some(i) = self.focus else {
            return (false, vec![]);
        };
        let n = self.members().len();
        match self.activate(i, s) {
            Some(true) => (true, vec![]),
            Some(false) if i == n + 1 => {
                (false, vec![UiAction::SettingsChanged(Box::new(s.clone()))])
            }
            _ => (false, vec![]),
        }
    }

    /// 等待新按键时绑定手柄按键；冲突动作自动互换。
    pub fn bind(&mut self, button: PadButton, s: &mut Settings) -> Vec<UiAction> {
        let Some(i) = self.listening.take() else {
            return vec![];
        };
        let action = PAD_ACTIONS[i].0;
        let name = action_name(action);
        self.note = match s.pad_binds.rebind(action, button) {
            Some(other) => crate::i18n::tr_args(
                "ui.pad.swapped",
                &[("button", &button.label()), ("action", &action_name(other))],
            ),
            None => crate::i18n::tr_args(
                "ui.pad.rebound",
                &[("action", &name), ("button", &button.label())],
            ),
        };
        vec![UiAction::SettingsChanged(Box::new(s.clone()))]
    }

    /// 绘制手柄按键设置页。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        panel(
            out,
            Self::column(size),
            &crate::i18n::tr_args(
                "ui.pad.title",
                &[("group", &crate::i18n::tr(PAD_GROUPS[self.group]))],
            ),
        );
        let members = self.members();
        for (row, &i) in members.iter().enumerate() {
            let action = PAD_ACTIONS[i].0;
            let r = Self::row(size, row);
            let active = self.listening == Some(i);
            if active || r.contains(pointer.0, pointer.1) {
                out.fill(r, if active { PANEL_LIGHT } else { SLOT_HOVER });
                if active {
                    out.frame(r, ACCENT, 1.0);
                }
            }
            out.text(
                r.x + 6.0,
                r.y + 4.0,
                action_name(action),
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            let shown = if self.listening == Some(i) {
                crate::i18n::tr("ui.pad.press")
            } else {
                s.pad_binds
                    .button_of(action)
                    .map_or_else(|| crate::i18n::tr("ui.pad.unbound"), PadButton::label)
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
        let next = crate::i18n::tr(PAD_GROUPS[(self.group + 1) % PAD_GROUPS.len()]);
        let hover = |i| Self::row(size, i).contains(pointer.0, pointer.1);
        button(
            out,
            Self::row(size, n),
            &crate::i18n::tr_args("ui.pad.switch_to", &[("group", &next)]),
            hover(n),
            true,
        );
        button(
            out,
            Self::row(size, n + 1),
            &crate::i18n::tr("ui.pad.reset"),
            hover(n + 1),
            true,
        );
        button(
            out,
            Self::row(size, n + 2),
            &crate::i18n::tr("ui.manage.back"),
            hover(n + 2),
            true,
        );
        if let Some(i) = self.focus.filter(|&i| i < n + 3) {
            draw_focus_ring(out, Self::row(size, i));
        }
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
