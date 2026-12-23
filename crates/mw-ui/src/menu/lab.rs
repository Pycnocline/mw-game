//! 暂停菜单里的实验功能页。只有装配入口给了实验清单（实验版）才会出现。
//!
//! 这里只管显示和点按：开关是否生效、为什么用不了，都由装配入口决定。

use super::{Menu, Page};
use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{is_left_press, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel};

/// 实验页上的一项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabRow {
    pub title: String,
    pub summary: String,
    /// 玩家是否打开了它。
    pub on: bool,
    /// 打开了却没生效的原因。
    pub problem: Option<String>,
}

impl LabRow {
    fn label(&self) -> String {
        let state = if self.on { "ui.lab.on" } else { "ui.lab.off" };
        format!("{}：{}", self.title, crate::i18n::tr(state))
    }
}

impl Menu {
    /// 各项之后是“跑性能测试”和“返回”。
    fn lab_rows(&self) -> usize {
        self.lab.len() + 2
    }

    fn lab_press(&mut self, row: Option<usize>) -> Vec<UiAction> {
        let Some(row) = row else {
            return vec![];
        };
        if row == self.lab.len() {
            self.sounds.push(crate::ui_audio::UiSound::Click);
            return vec![UiAction::LabBench];
        }
        match self.lab.get_mut(row) {
            Some(item) => {
                item.on = !item.on;
                item.problem = None;
                self.sounds.push(crate::ui_audio::UiSound::Toggle(item.on));
                vec![UiAction::ToggleLab(row, item.on)]
            }
            None => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                self.open_page(Page::Main);
                vec![]
            }
        }
    }

    pub(super) fn lab_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let len = self.lab_rows();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.main_focus = None;
                vec![]
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                self.open_page(Page::Main);
                vec![]
            }
            UiEvent::Key(Key::Up) => {
                self.main_focus = Some(self.main_focus.map_or(0, |i| (i + len - 1) % len));
                vec![]
            }
            UiEvent::Key(Key::Down) => {
                self.main_focus = Some(self.main_focus.map_or(0, |i| (i + 1) % len));
                vec![]
            }
            UiEvent::Key(Key::Enter) => self.lab_press(self.main_focus),
            _ if is_left_press(ev) => self.lab_press(self.hit_row(len)),
            _ => vec![],
        }
    }

    pub(super) fn draw_lab(&self, out: &mut DrawList) {
        let rows = self.lab_rows();
        let column = self.column(rows);
        panel(out, column, &crate::i18n::tr("ui.lab.title"));
        let (px, py) = self.pointer;
        let mut shown = None;
        for i in 0..rows {
            let r = self.row(rows, i);
            let active = r.contains(px, py) || self.main_focus == Some(i);
            let bench = i == self.lab.len();
            let label = self.lab.get(i).map_or_else(
                || crate::i18n::tr(if bench { "ui.lab.bench" } else { "ui.lab.back" }),
                LabRow::label,
            );
            button(out, r, &label, active, true);
            if self.main_focus == Some(i) {
                draw_focus_ring(out, r);
            }
            if active {
                shown = match self.lab.get(i) {
                    Some(row) => Some(row.problem.clone().unwrap_or_else(|| row.summary.clone())),
                    None => bench.then(|| crate::i18n::tr("ui.lab.bench_note")),
                };
            }
        }
        // 说明压在深色遮罩上：指着哪项讲哪项，没指着就提醒风险。
        let below = Rect::new(column.x, column.bottom() + 8.0, column.w, TEXT_SIZE);
        let text = shown.unwrap_or_else(|| crate::i18n::tr("ui.lab.note"));
        out.plain_text(
            below.x + below.w / 2.0,
            below.y.min(self.size.1 - TEXT_SIZE - 4.0),
            text,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Center,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn menu() -> Menu {
        let mut menu = Menu::new((800., 600.), Settings::default());
        menu.lab = vec![LabRow {
            title: "实验甲".into(),
            summary: String::new(),
            on: false,
            problem: None,
        }];
        menu
    }

    #[test]
    fn entry_appears_only_with_experiments_and_toggles() {
        let plain = Menu::new((800., 600.), Settings::default());
        assert!(!plain.main_items().contains(&"ui.menu.lab"));
        let mut menu = menu();
        let at = menu
            .main_items()
            .iter()
            .position(|k| *k == "ui.menu.lab")
            .unwrap();
        assert!(menu.main_action(Some(at)).is_empty());
        assert_eq!(menu.page, Page::Lab);
        menu.event(&UiEvent::Key(Key::Down));
        let actions = menu.event(&UiEvent::Key(Key::Enter));
        assert_eq!(actions, vec![UiAction::ToggleLab(0, true)]);
        assert!(menu.lab[0].on);
        menu.event(&UiEvent::Key(Key::Down));
        let actions = menu.event(&UiEvent::Key(Key::Enter));
        assert_eq!(actions, vec![UiAction::LabBench]);
        menu.event(&UiEvent::Key(Key::Escape));
        assert_eq!(menu.page, Page::Main);
    }
}
