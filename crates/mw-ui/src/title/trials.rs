//! 功能试玩页：每个场景一行，点一下交出它的标识。场景怎么搭由宿主决定。
//!
//! 名称和说明按 `ui.trial.<标识>.name`、`.desc` 两个语言包键取。

use super::{Title, TitleAction};
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel};

const ROW: f32 = 40.0;
const GAP: f32 = 4.0;

impl Title {
    /// 附带功能试玩场景的标识，左下角随之出现入口。
    pub fn with_trials(mut self, ids: Vec<&'static str>) -> Self {
        self.trials.set_ids(ids);
        self
    }
}

pub(super) struct TrialsPage {
    size: (f32, f32),
    pointer: (f32, f32),
    ids: Vec<&'static str>,
    scroll: usize,
    focus: usize,
}

impl TrialsPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            size,
            pointer: (0.0, 0.0),
            ids: Vec::new(),
            scroll: 0,
            focus: 0,
        }
    }

    pub(super) fn set_ids(&mut self, ids: Vec<&'static str>) {
        self.ids = ids;
        self.reset();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.follow();
    }

    pub(super) fn reset(&mut self) {
        (self.scroll, self.focus) = (0, 0);
    }

    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(360.0, 560.0);
        let h = (self.size.1 - 24.0).max(240.0);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn back_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.right() - PAD - 88.0, p.bottom() - PAD - 26.0, 88.0, 26.0)
    }

    fn visible(&self) -> usize {
        let room = self.panel_rect().h - 28.0 - 26.0 - 2.0 * PAD;
        ((room / (ROW + GAP)) as usize).max(1)
    }

    /// 第 `slot` 个可见行。
    fn row(&self, slot: usize) -> Rect {
        let p = self.panel_rect();
        let y = p.y + 28.0 + slot as f32 * (ROW + GAP);
        Rect::new(p.x + PAD, y, p.w - 2.0 * PAD, ROW)
    }

    /// 让焦点行留在可见范围内。
    fn follow(&mut self) {
        let visible = self.visible();
        let last = self.ids.len().saturating_sub(visible);
        self.scroll = self
            .scroll
            .clamp((self.focus + 1).saturating_sub(visible), self.focus);
        self.scroll = self.scroll.min(last);
    }

    fn hit(&self) -> Option<usize> {
        (0..self.visible())
            .find(|&slot| self.row(slot).contains(self.pointer.0, self.pointer.1))
            .map(|slot| self.scroll + slot)
            .filter(|&i| i < self.ids.len())
    }

    fn open(&self, i: usize) -> Vec<TitleAction> {
        let id = self.ids.get(i);
        id.map(|id| TitleAction::OpenTrial { id })
            .into_iter()
            .collect()
    }

    /// 返回要交给宿主的动作，以及是否关闭本页。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        let last = self.ids.len().saturating_sub(1);
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if let Some(i) = self.hit() {
                    self.focus = i;
                }
            }
            UiEvent::Scroll(d) => {
                let max = self.ids.len().saturating_sub(self.visible()) as i64;
                self.scroll = (self.scroll as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Key(Key::Up) => {
                self.focus = self.focus.saturating_sub(1);
                self.follow();
            }
            UiEvent::Key(Key::Down) => {
                self.focus = (self.focus + 1).min(last);
                self.follow();
            }
            UiEvent::Key(Key::Enter) => return (self.open(self.focus), false),
            UiEvent::Key(Key::Escape) => return (vec![], true),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if let Some(i) = self.hit() {
                    return (self.open(i), false);
                }
                let close = self.back_rect().contains(self.pointer.0, self.pointer.1);
                return (vec![], close);
            }
            _ => {}
        }
        (vec![], false)
    }

    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.trials"));
        let shown = self.ids.iter().enumerate().skip(self.scroll);
        for (slot, (i, id)) in shown.take(self.visible()).enumerate() {
            let r = self.row(slot);
            button(out, r, "", i == self.focus, true);
            let name = crate::i18n::tr(&format!("ui.trial.{id}.name"));
            let desc = crate::i18n::tr(&format!("ui.trial.{id}.desc"));
            out.text(r.x + PAD, r.y + 6.0, name, TITLE_SIZE, TEXT, Align::Left);
            out.text(
                r.x + PAD,
                r.y + 23.0,
                desc,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            if i == self.focus {
                draw_focus_ring(out, r);
            }
        }
        let back = self.back_rect();
        let hover = back.contains(self.pointer.0, self.pointer.1);
        button(out, back, &crate::i18n::tr("ui.manage.back"), hover, true);
    }
}
