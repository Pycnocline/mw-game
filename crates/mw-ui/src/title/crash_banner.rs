//! 标题页崩溃提示横幅与只读报告查看器。
//!
//! 只负责界面状态与 [`TitleAction::DismissCrashBanner`] 动作发射，
//! 不直接读写磁盘或访问诊断目录。

use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::title::TitleAction;
use crate::widgets::{button, panel};

const BANNER_HEIGHT: f32 = 36.0;
const BANNER_MARGIN: f32 = 16.0;
const BTN_W: f32 = 64.0;
const BTN_H: f32 = 24.0;
const LINE_H: f32 = 16.0;
const MAX_LINE_CHARS: usize = 84;
const BANNER_BG: Color = Color(78, 30, 26, 232);

/// 启动时检测到的新崩溃报告展示数据（报告正文须已脱敏，不含种子值）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashBanner {
    /// 崩溃报告文件名（例如 `crash-1700000000.txt`）。
    pub file_name: String,
    /// 已脱敏的崩溃报告正文。
    pub report: String,
}

pub(super) struct CrashBannerView {
    banner: Option<CrashBanner>,
    lines: Vec<String>,
    open: bool,
    scroll: usize,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl CrashBannerView {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            banner: None,
            lines: Vec::new(),
            open: false,
            scroll: 0,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub(super) fn set_banner(&mut self, banner: Option<CrashBanner>) {
        self.lines = banner
            .as_ref()
            .map(|b| wrap_report(&b.report, MAX_LINE_CHARS))
            .unwrap_or_default();
        self.banner = banner;
        self.open = false;
        self.scroll = 0;
    }

    pub(super) fn banner(&self) -> Option<&CrashBanner> {
        self.banner.as_ref()
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    fn banner_rect(&self) -> Rect {
        let w = (self.size.0 - 2.0 * BANNER_MARGIN).clamp(320.0, 760.0);
        Rect::new(((self.size.0 - w) / 2.0).floor(), 14.0, w, BANNER_HEIGHT)
    }

    pub(super) fn banner_buttons(&self) -> (Rect, Rect) {
        let r = self.banner_rect();
        let y = r.y + (r.h - BTN_H) / 2.0;
        let dismiss = Rect::new(r.right() - PAD - BTN_W, y, BTN_W, BTN_H);
        let view = Rect::new(dismiss.x - 8.0 - BTN_W, y, BTN_W, BTN_H);
        (view, dismiss)
    }

    fn modal_rect(&self) -> Rect {
        let w = (self.size.0 - 48.0).clamp(400.0, 760.0);
        let h = (self.size.1 - 64.0).clamp(260.0, 480.0);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn modal_buttons(&self) -> (Rect, Rect) {
        let p = self.modal_rect();
        let y = p.bottom() - PAD - 28.0;
        let close = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let dismiss = Rect::new(close.x - 108.0, y, 100.0, 28.0);
        (dismiss, close)
    }

    fn visible_lines(&self) -> usize {
        let p = self.modal_rect();
        let body_h = (p.h - 44.0 - 46.0).max(LINE_H);
        (body_h / LINE_H).floor() as usize
    }

    fn clamp_scroll(&mut self) {
        let max_scroll = self.lines.len().saturating_sub(self.visible_lines());
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
    }

    /// 处理横幅交互；返回 `(动作, 事件是否被消费)`。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        let Some(banner) = self.banner.as_ref() else {
            return (vec![], false);
        };
        if self.open {
            match *ev {
                UiEvent::Move { x, y } => self.pointer = (x, y),
                UiEvent::Key(Key::Escape) => self.open = false,
                UiEvent::Key(Key::Down) => {
                    self.scroll = self.scroll.saturating_add(1);
                    self.clamp_scroll();
                }
                UiEvent::Key(Key::Up) => {
                    self.scroll = self.scroll.saturating_sub(1);
                }
                UiEvent::Press {
                    button: Button::Left,
                    ..
                } => {
                    let (dismiss, close) = self.modal_buttons();
                    let (x, y) = self.pointer;
                    if close.contains(x, y) {
                        self.open = false;
                    } else if dismiss.contains(x, y) {
                        let file_name = banner.file_name.clone();
                        self.set_banner(None);
                        return (vec![TitleAction::DismissCrashBanner { file_name }], true);
                    }
                }
                _ => {}
            }
            return (vec![], true);
        }
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                (vec![], false)
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (view, dismiss) = self.banner_buttons();
                let (x, y) = self.pointer;
                if view.contains(x, y) {
                    self.open = true;
                    self.scroll = 0;
                    return (vec![], true);
                }
                if dismiss.contains(x, y) {
                    let file_name = banner.file_name.clone();
                    self.set_banner(None);
                    return (vec![TitleAction::DismissCrashBanner { file_name }], true);
                }
                (vec![], false)
            }
            _ => (vec![], false),
        }
    }

    pub(super) fn draw_banner(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
        let r = self.banner_rect();
        let (view, dismiss) = self.banner_buttons();
        out.fill(r, BANNER_BG);
        out.frame(r, WARN, 1.0);
        let msg = crate::i18n::tr_args("ui.title.crash_banner", &[("file", &banner.file_name)]);
        let shown = truncate_chars(&msg, ((view.x - r.x - PAD) / 7.5).max(16.0) as usize);
        out.text(
            r.x + PAD,
            r.y + (r.h - TEXT_SIZE) / 2.0,
            shown,
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        button(
            out,
            view,
            &crate::i18n::tr("ui.title.crash_view"),
            hover(view),
            true,
        );
        button(
            out,
            dismiss,
            &crate::i18n::tr("ui.title.crash_dismiss"),
            hover(dismiss),
            true,
        );
    }

    pub(super) fn draw_modal(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.modal_rect();
        let title = crate::i18n::tr_args(
            "ui.title.crash_viewer_title",
            &[("file", &banner.file_name)],
        );
        panel(out, p, &title);
        let body = Rect::new(p.x + PAD, p.y + 42.0, p.w - 2.0 * PAD, p.h - 90.0);
        out.fill(body, SLOT);
        out.frame(body, PANEL_LIGHT, 1.0);
        let count = self.visible_lines();
        for (i, line) in self.lines.iter().skip(self.scroll).take(count).enumerate() {
            out.text(
                body.x + 8.0,
                body.y + 6.0 + i as f32 * LINE_H,
                line.clone(),
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
        }
        let (dismiss, close) = self.modal_buttons();
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        button(
            out,
            dismiss,
            &crate::i18n::tr("ui.title.crash_dismiss"),
            hover(dismiss),
            true,
        );
        button(
            out,
            close,
            &crate::i18n::tr("ui.title.crash_close"),
            hover(close),
            true,
        );
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn wrap_report(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut buf = String::new();
        for ch in raw.chars() {
            if buf.chars().count() >= max_chars {
                lines.push(std::mem::take(&mut buf));
            }
            buf.push(ch);
        }
        if !buf.is_empty() {
            lines.push(buf);
        }
    }
    lines
}
