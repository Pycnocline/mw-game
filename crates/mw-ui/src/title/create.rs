//! 新建世界页：输入种子（数字或文字，留空随机）、世界类型与可选玩法包，确认后交给调用方创建。
//!
//! 只维护输入状态并产出 [`TitleAction::CreateWorld`]，种子文字怎么变成数字由调用方决定。

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::title::{PackSelection, TitleAction, WorldProfileKind};
use crate::widgets::{button, draw_focus_ring, panel};

/// 种子输入框最多容纳的字符数。
const MAX_SEED_CHARS: usize = 64;
const PACK_COUNT: usize = 5;
/// 焦点顺序：0=世界类型，1..=5=玩法包，6=创建，7=返回。
const FOCUS_COUNT: usize = 1 + PACK_COUNT + 2;
const FOCUS_CREATE: usize = 1 + PACK_COUNT;
const FOCUS_BACK: usize = FOCUS_CREATE + 1;

pub(super) struct CreatePage {
    buf: String,
    profile: WorldProfileKind,
    packs: PackSelection,
    size: (f32, f32),
    pointer: (f32, f32),
    focus: Option<usize>,
}

impl CreatePage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            buf: String::new(),
            profile: WorldProfileKind::Stable,
            packs: PackSelection::default(),
            size,
            pointer: (0.0, 0.0),
            focus: None,
        }
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// 打开页面时清空上次输入并重置为稳定世界与默认玩法包。
    pub(super) fn reset(&mut self) {
        self.buf.clear();
        self.profile = WorldProfileKind::Stable;
        self.packs = PackSelection::default();
        self.focus = None;
    }

    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(360.0, 540.0);
        let h = 332.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn field(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 72.0, p.w - 2.0 * PAD, 28.0)
    }

    fn profile_button(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 134.0, 200.0, 28.0)
    }

    fn pack_button(&self, index: usize) -> Rect {
        let p = self.panel_rect();
        let col = (index % 3) as f32;
        let row = (index / 3) as f32;
        let gap = 8.0;
        let bw = ((p.w - 2.0 * PAD - 2.0 * gap) / 3.0).floor();
        Rect::new(
            p.x + PAD + col * (bw + gap),
            p.y + 216.0 + row * 34.0,
            bw,
            28.0,
        )
    }

    fn buttons(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let create = Rect::new(back.x - 112.0, y, 104.0, 28.0);
        (create, back)
    }

    fn create(&self) -> Vec<TitleAction> {
        vec![TitleAction::CreateWorld {
            seed_text: self.buf.trim().to_owned(),
            profile: self.profile,
            packs: self.packs,
        }]
    }

    fn pack_label(&self, index: usize) -> String {
        let name = crate::i18n::tr(PackSelection::label_key(index));
        let mark = crate::i18n::tr(if self.packs.get(index) {
            "ui.title.pack_on"
        } else {
            "ui.title.pack_off"
        });
        format!("{name}: {mark}")
    }

    /// 返回 `(动作, 是否退出本页)`。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
            }
            UiEvent::Key(Key::Escape) => return (vec![], true),
            UiEvent::Key(Key::Up | Key::Left) => {
                self.focus = Some(
                    self.focus
                        .map_or(FOCUS_CREATE, |i| (i + FOCUS_COUNT - 1) % FOCUS_COUNT),
                );
            }
            UiEvent::Key(Key::Down | Key::Right | Key::Tab) => {
                self.focus = Some(self.focus.map_or(FOCUS_CREATE, |i| (i + 1) % FOCUS_COUNT));
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                Some(0) => self.profile = self.profile.next(),
                Some(i) if (1..=PACK_COUNT).contains(&i) => self.packs.toggle(i - 1),
                Some(FOCUS_BACK) => return (vec![], true),
                Some(FOCUS_CREATE) | None => return (self.create(), false),
                _ => {}
            },
            UiEvent::Key(Key::Backspace) => {
                self.buf.pop();
            }
            UiEvent::Char(c) if !c.is_control() && self.buf.chars().count() < MAX_SEED_CHARS => {
                self.buf.push(c);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (create, back) = self.buttons();
                let profile_btn = self.profile_button();
                let (x, y) = self.pointer;
                if profile_btn.contains(x, y) {
                    self.profile = self.profile.next();
                    return (vec![], false);
                }
                for idx in 0..PACK_COUNT {
                    if self.pack_button(idx).contains(x, y) {
                        self.packs.toggle(idx);
                        return (vec![], false);
                    }
                }
                if create.contains(x, y) {
                    return (self.create(), false);
                }
                if back.contains(x, y) {
                    return (vec![], true);
                }
            }
            _ => {}
        }
        (vec![], false)
    }

    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.create_title"));
        out.text(
            p.x + PAD,
            p.y + 48.0,
            crate::i18n::tr("ui.title.seed_label"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        let field = self.field();
        out.fill(field, SLOT);
        out.frame(field, ACCENT_DIM, 1.0);
        let shown = if self.buf.is_empty() {
            (crate::i18n::tr("ui.title.seed_hint"), TEXT_DIM)
        } else {
            (format!("{}_", self.buf), TEXT)
        };
        out.text(
            field.x + 6.0,
            field.y + 7.0,
            shown.0,
            TEXT_SIZE,
            shown.1,
            Align::Left,
        );
        out.text(
            p.x + PAD,
            p.y + 114.0,
            crate::i18n::tr("ui.title.profile_label"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let profile_btn = self.profile_button();
        button(
            out,
            profile_btn,
            &crate::i18n::tr(self.profile.label_key()),
            hover(profile_btn) || self.focus == Some(0),
            true,
        );
        if self.profile == WorldProfileKind::Test {
            out.text(
                p.x + PAD,
                p.y + 172.0,
                crate::i18n::tr("ui.title.profile_test_warn"),
                TEXT_SIZE,
                WARN,
                Align::Left,
            );
        }
        out.text(
            p.x + PAD,
            p.y + 196.0,
            crate::i18n::tr("ui.title.packs_label"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        for idx in 0..PACK_COUNT {
            let r = self.pack_button(idx);
            let label = self.pack_label(idx);
            button(
                out,
                r,
                &label,
                hover(r) || self.focus == Some(1 + idx),
                true,
            );
        }
        let (create, back) = self.buttons();
        button(
            out,
            create,
            &crate::i18n::tr("ui.title.create"),
            hover(create) || self.focus == Some(FOCUS_CREATE),
            true,
        );
        button(
            out,
            back,
            &crate::i18n::tr("ui.manage.back"),
            hover(back) || self.focus == Some(FOCUS_BACK),
            true,
        );
        if let Some(r) = match self.focus {
            Some(0) => Some(profile_btn),
            Some(i) if (1..=PACK_COUNT).contains(&i) => Some(self.pack_button(i - 1)),
            Some(FOCUS_CREATE) => Some(create),
            Some(FOCUS_BACK) => Some(back),
            _ => None,
        } {
            draw_focus_ring(out, r);
        }
    }
}
