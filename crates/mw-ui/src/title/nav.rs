//! 标题主菜单的按钮位置、命中和点选结果。
#![forbid(unsafe_code)]

use super::{Title, TitleAction, CREDITS, GAP, ITEMS, ROW, TRIALS, WIDTH};
use crate::draw::{DrawList, Rect};
use crate::widgets::{button, draw_focus_ring};

impl Title {
    /// 手机上该不该叫出软键盘。新建页随时收字，但多数人不填种子，点了输入框才叫。
    pub fn wants_keyboard(&self) -> bool {
        self.is_text_editing()
            && (!self.in_create
                || self
                    .create
                    .field()
                    .contains(self.create.pointer.0, self.create.pointer.1))
    }

    pub(super) fn row(&self, i: usize) -> Rect {
        let top = (self.size.1 * 0.32).floor();
        Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor(),
            top + i as f32 * (ROW + GAP),
            WIDTH,
            ROW,
        )
    }

    pub(super) fn enabled(&self, i: usize) -> bool {
        (i != 1 || self.has_save) && (i != TRIALS || !self.trials.is_empty())
    }

    fn credits_rect(&self) -> Rect {
        Rect::new(self.size.0 - 98.0, self.size.1 - 38.0, 88.0, 28.0)
    }

    fn trials_rect(&self) -> Rect {
        Rect::new(10.0, self.size.1 - 38.0, 120.0, 28.0)
    }

    pub(super) fn hit(&self) -> Option<usize> {
        if self.credits_rect().contains(self.pointer.0, self.pointer.1) {
            return Some(CREDITS);
        }
        let trials = self.trials_rect();
        if self.enabled(TRIALS) && trials.contains(self.pointer.0, self.pointer.1) {
            return Some(TRIALS);
        }
        (0..ITEMS.len()).find(|&i| self.row(i).contains(self.pointer.0, self.pointer.1))
    }

    pub(super) fn draw_corner_buttons(&self, out: &mut DrawList) {
        self.corner(out, CREDITS, self.credits_rect(), "ui.title.credits");
        if self.enabled(TRIALS) {
            self.corner(out, TRIALS, self.trials_rect(), "ui.title.trials");
        }
    }

    fn corner(&self, out: &mut DrawList, item: usize, r: Rect, key: &str) {
        let focused = self.focus == Some(item);
        let active = focused || r.contains(self.pointer.0, self.pointer.1);
        button(out, r, &crate::i18n::tr(key), active, true);
        if focused {
            draw_focus_ring(out, r);
        }
    }

    pub(super) fn activate(&mut self, item: Option<usize>) -> Vec<TitleAction> {
        let Some(idx) = item else {
            return vec![];
        };
        if !self.enabled(idx) {
            self.sounds.push(crate::ui_audio::UiSound::Denied);
            return vec![];
        }
        match idx {
            0 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.open_create();
                vec![]
            }
            1 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                vec![TitleAction::Continue]
            }
            2 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.connect.reset();
                self.in_connect = true;
                vec![]
            }
            3 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.in_manage = true;
                vec![]
            }
            4 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.in_settings = true;
                vec![]
            }
            5 => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                vec![TitleAction::Exit]
            }
            CREDITS => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.credits.reset();
                self.in_credits = true;
                vec![]
            }
            TRIALS => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.trials.reset();
                self.in_trials = true;
                vec![]
            }
            _ => vec![],
        }
    }

    pub(super) fn open_create(&mut self) {
        self.create.reset();
        self.in_create = true;
    }
}
