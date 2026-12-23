//! 世界创建与加载页：展示标题、当前阶段、横向动画进度条和取消按钮。
//!
//! 本模块只负责纯状态与绘制命令生成，不碰窗口、图形设备或线程。

mod state;

pub use state::{LoadingKind, LoadingPhase, LoadingProgress, LoadingState, MAX_LOADING_FRACTION};

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::settings::Settings;
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{button, draw_focus_ring, panel};

const SHEEN_WIDTH: f32 = 0.16;
const PANEL_WIDTH: f32 = 460.0;
const LINE_H: f32 = 22.0;
const BAR_H: f32 = 14.0;
const BUTTON_H: f32 = 30.0;
const HEAD_H: f32 = 38.0;

/// 加载页发出的交互动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingAction {
    Cancel,
}

/// 加载画面布局与绘制入口。
#[derive(Debug)]
pub struct LoadingScreen {
    pub state: LoadingState,
    pointer: (f32, f32),
    focus: bool,
    sounds: Vec<UiSound>,
}

impl LoadingScreen {
    pub fn new(kind: LoadingKind, phase: LoadingPhase) -> Self {
        Self {
            state: LoadingState::new(kind, phase),
            pointer: (-1.0, -1.0),
            focus: false,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空待播放的加载页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let w = PANEL_WIDTH.min((size.0 - 16.0).max(200.0));
        let detail_h = if self.state.detail.is_some() {
            LINE_H
        } else {
            0.0
        };
        let h = HEAD_H + LINE_H + BAR_H + detail_h + BUTTON_H + PAD * 4.0;
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn button_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        let w = 140.0f32.min(p.w - 2.0 * PAD);
        Rect::new(
            p.x + ((p.w - w) / 2.0).floor(),
            p.bottom() - BUTTON_H - PAD,
            w,
            BUTTON_H,
        )
    }

    /// 处理一次界面输入。点击取消按钮、焦点回车或按 Esc 均请求取消。
    pub fn event(&mut self, size: (f32, f32), ev: &UiEvent) -> Option<LoadingAction> {
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = false;
                None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let hit = self
                    .button_rect(size)
                    .contains(self.pointer.0, self.pointer.1);
                if hit {
                    self.sounds.push(UiSound::Back);
                }
                hit.then_some(LoadingAction::Cancel)
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                Some(LoadingAction::Cancel)
            }
            UiEvent::Key(Key::Tab | Key::Down | Key::Up | Key::Left | Key::Right) => {
                self.focus = true;
                None
            }
            UiEvent::Key(Key::Enter) if self.focus => {
                self.sounds.push(UiSound::Back);
                Some(LoadingAction::Cancel)
            }
            _ => None,
        }
    }

    /// 输出加载页绘制命令。
    pub fn draw(&self, size: (f32, f32), settings: &Settings, out: &mut DrawList) {
        out.look = settings.look();
        out.fill(Rect::new(0.0, 0.0, size.0, size.1), SCRIM);
        let p = self.panel_rect(size);
        panel(out, p, &crate::i18n::tr(self.state.kind.title_key()));
        let mut y = p.y + HEAD_H;
        out.text(
            p.x + PAD,
            y,
            self.state.phase_text(),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        y += LINE_H;
        draw_loading_bar(
            out,
            Rect::new(p.x + PAD, y, p.w - 2.0 * PAD, BAR_H),
            &self.state,
        );
        y += BAR_H + PAD;
        if let Some(detail) = &self.state.detail {
            out.text(p.x + PAD, y, detail, TEXT_SIZE, WARN, Align::Left);
        }
        let btn = self.button_rect(size);
        let hover = btn.contains(self.pointer.0, self.pointer.1) || self.focus;
        button(out, btn, &crate::i18n::tr("ui.loading.cancel"), hover, true);
        if self.focus {
            draw_focus_ring(out, btn);
        }
    }
}

fn draw_loading_bar(out: &mut DrawList, rect: Rect, state: &LoadingState) {
    out.fill(rect, SLOT);
    match state.displayed_fraction() {
        Some(frac) => {
            let fill_w = (rect.w * frac.clamp(0.0, MAX_LOADING_FRACTION)).max(0.0);
            if fill_w > 0.0 {
                out.fill(Rect::new(rect.x, rect.y, fill_w, rect.h), ACCENT_DIM);
                let sheen_w = (rect.w * SHEEN_WIDTH).min(fill_w);
                let sx = rect.x + (fill_w - sheen_w).max(0.0) * state.sheen_offset();
                out.fill(Rect::new(sx, rect.y, sheen_w, rect.h), ACCENT);
            }
        }
        None => {
            let (start, width) = state.indeterminate_segment();
            out.fill(
                Rect::new(rect.x + rect.w * start, rect.y, rect.w * width, rect.h),
                ACCENT,
            );
        }
    }
    out.frame(rect, PANEL_EDGE, 1.0);
}

#[cfg(test)]
mod tests;
