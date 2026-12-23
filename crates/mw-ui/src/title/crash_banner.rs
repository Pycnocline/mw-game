//! 标题页崩溃提示横幅与只读报告查看器。
//!
//! 只负责界面状态与 [`TitleAction::DismissCrashBanner`] 动作发射，
//! 不直接读写磁盘或访问诊断目录。

use crate::draw::{Color, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::skin::Look;
use crate::theme::*;
use crate::title::TitleAction;
use crate::ui_audio::UiSound;

const BANNER_HEIGHT: f32 = 36.0;
const BANNER_MARGIN: f32 = 16.0;
const BTN_W: f32 = 64.0;
const BTN_H: f32 = 24.0;
pub(super) const LINE_H: f32 = 16.0;
const MAX_LINE_CHARS: usize = 84;
const BANNER_BG_DARK: Color = Color(78, 30, 26, 235);
const BANNER_BG_LIGHT: Color = Color(252, 232, 230, 238);
const BANNER_BG_CLASSIC: Color = Color(207, 175, 170, 238);

/// 随外观选取高对比度的崩溃横幅底色与描边，避免浅色模式下深底黑字。
pub(super) fn banner_palette(look: Look) -> (Color, Color, Color) {
    match look {
        Look::Light => {
            let p = look.palette().expect("light palette");
            (BANNER_BG_LIGHT, p.warn, p.ink)
        }
        Look::Classic => {
            let p = look.palette().expect("classic palette");
            (BANNER_BG_CLASSIC, p.warn, p.ink)
        }
        Look::Dark | Look::Raw => (BANNER_BG_DARK, WARN, TEXT),
    }
}

/// 启动时检测到的新崩溃报告展示数据（报告正文须已脱敏，不含种子值）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashBanner {
    /// 崩溃报告文件名（例如 `crash-1700000000.txt`）。
    pub file_name: String,
    /// 已脱敏的崩溃报告正文。
    pub report: String,
}

pub(super) struct CrashBannerView {
    pub(super) banner: Option<CrashBanner>,
    pub(super) lines: Vec<String>,
    open: bool,
    pub(super) scroll: usize,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    sounds: Vec<UiSound>,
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
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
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

    pub(super) fn banner_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let w = (self.size.0 - 2.0 * BANNER_MARGIN)
            .clamp(220.0, 760.0)
            .min(max_w);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            14.0,
            w,
            BANNER_HEIGHT,
        )
    }

    pub(super) fn banner_buttons(&self) -> (Rect, Rect) {
        let r = self.banner_rect();
        let y = r.y + (r.h - BTN_H) / 2.0;
        let dismiss = Rect::new(r.right() - PAD - BTN_W, y, BTN_W, BTN_H);
        let view = Rect::new(dismiss.x - 8.0 - BTN_W, y, BTN_W, BTN_H);
        (view, dismiss)
    }

    pub(super) fn modal_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(160.0);
        let w = (self.size.0 - 32.0).clamp(240.0, 760.0).min(max_w);
        let h = (self.size.1 - 48.0).clamp(220.0, 480.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn modal_buttons(&self) -> (Rect, Rect) {
        let p = self.modal_rect();
        let y = p.bottom() - PAD - 28.0;
        let close = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let dismiss = Rect::new(close.x - 108.0, y, 100.0, 28.0);
        (dismiss, close)
    }

    pub(super) fn visible_lines(&self) -> usize {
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
                UiEvent::Scroll(d) => {
                    self.scroll = (self.scroll as i64 + i64::from(d) * 2).max(0) as usize;
                    self.clamp_scroll();
                }
                UiEvent::Key(Key::Escape) => {
                    self.open = false;
                    self.sounds.push(UiSound::Back);
                }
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
                        self.sounds.push(UiSound::Back);
                    } else if dismiss.contains(x, y) {
                        let file_name = banner.file_name.clone();
                        self.set_banner(None);
                        self.sounds.push(UiSound::Back);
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
                    self.sounds.push(UiSound::Click);
                    return (vec![], true);
                }
                if dismiss.contains(x, y) {
                    let file_name = banner.file_name.clone();
                    self.set_banner(None);
                    self.sounds.push(UiSound::Back);
                    return (vec![TitleAction::DismissCrashBanner { file_name }], true);
                }
                (vec![], false)
            }
            _ => (vec![], false),
        }
    }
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
