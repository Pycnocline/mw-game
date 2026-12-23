//! 统一外观的基础交互控件：按钮、页签、滚动条、滑条与输入框外框。
//!
//! 全部控件只依赖 [`crate::theme`] 语义色与 [`crate::skin::Look`]，
//! 尺寸边界按小屏/手机安全裁剪，不溢出矩形。

use crate::draw::{Align, DrawList, Rect};
use crate::pixel::{pressed, raised, RAISED};
use crate::skin::Look;
use crate::theme::*;

/// 按钮的交互状态，供通用按钮与金属按钮共用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonState {
    /// 指针悬停在按钮上。
    pub hover: bool,
    /// 按钮正在被按下。
    pub pressed: bool,
    /// 按钮处于选中/开启态。
    pub active: bool,
    /// 是否可交互。
    pub enabled: bool,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self {
            hover: false,
            pressed: false,
            active: false,
            enabled: true,
        }
    }
}

/// 按通用按钮样式绘制，兼容原有签名。
pub fn button(out: &mut DrawList, rect: Rect, label: &str, hover: bool, enabled: bool) {
    button_state(
        out,
        rect,
        label,
        ButtonState {
            hover,
            enabled,
            ..ButtonState::default()
        },
    );
}

/// 按完整交互状态（悬停/按下/选中/禁用）绘制通用按钮，自动适配四种外观。
pub fn button_state(out: &mut DrawList, rect: Rect, label: &str, state: ButtonState) {
    let active_hover = state.hover && state.enabled;
    let active_press = state.pressed && state.enabled;
    let highlight = state.enabled && (active_hover || active_press || state.active);
    if let Some(p) = out.look.palette() {
        if out.look.flat() {
            let bg = if !state.enabled || state.active {
                p.band
            } else if active_press {
                p.well
            } else if active_hover {
                p.well_hover
            } else {
                p.button
            };
            let border = if highlight { p.accent } else { p.border };
            let width = if highlight { 2.0 } else { 1.0 };
            out.fill(rect, bg);
            out.frame(rect, border, width);
        } else {
            if active_press {
                pressed(out, rect, RAISED);
            } else {
                raised(out, rect, RAISED);
            }
            if highlight {
                out.frame(rect.inset(2.0), p.accent, 2.0);
            }
        }
    } else {
        let bg = if !state.enabled {
            SLOT
        } else if active_press {
            PANEL_EDGE
        } else if state.active || active_hover {
            PANEL_LIGHT
        } else {
            SLOT
        };
        let border = if highlight { ACCENT } else { PANEL_EDGE };
        let width = if state.enabled { 2.0 } else { 1.0 };
        out.fill(rect, bg);
        out.frame(rect, border, width);
    }
    let color = if !state.enabled {
        TEXT_DIM
    } else if state.active {
        ACCENT
    } else {
        TEXT
    };
    let dy = if active_press { 1.0 } else { 0.0 };
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0 + dy,
        label,
        TITLE_SIZE,
        color,
        Align::Center,
    );
}

/// 通用页签：选中态带底色抬升与底部强调条，悬停与未选中清晰区分。
pub fn tab(out: &mut DrawList, rect: Rect, label: &str, active: bool, hover: bool) {
    let (bg, border, border_w, fg) = if active {
        (PANEL_LIGHT, PANEL_LIGHT, 1.0, TEXT)
    } else if hover {
        (SLOT_HOVER, ACCENT, 1.0, TEXT)
    } else {
        (SLOT, PANEL_EDGE, 1.0, TEXT_DIM)
    };
    out.fill(rect, bg);
    out.frame(rect, border, border_w);
    if active && rect.h >= 3.0 {
        out.fill(Rect::new(rect.x, rect.bottom() - 3.0, rect.w, 3.0), ACCENT);
    }
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TEXT_SIZE) / 2.0,
        label,
        TEXT_SIZE,
        fg,
        Align::Center,
    );
}

/// 通用竖向滚动条：`active` 表示正在悬停或拖动滑块。
pub fn scrollbar(
    out: &mut DrawList,
    track: Rect,
    first: usize,
    total: usize,
    visible: usize,
    active: bool,
) {
    out.fill(track, SLOT);
    out.frame(track, PANEL_EDGE, 1.0);
    if total <= visible || total == 0 || track.h <= 0.0 || track.w <= 0.0 {
        return;
    }
    let frac = (visible as f32 / total as f32).clamp(0.0, 1.0);
    let h = (track.h * frac).max(14.0).min(track.h);
    let max_first = total - visible;
    let y = track.y + (track.h - h) * (first.min(max_first) as f32 / max_first as f32);
    let inset = if track.w >= 4.0 { 1.0 } else { 0.0 };
    let thumb = Rect::new(track.x + inset, y, track.w - 2.0 * inset, h);
    out.fill(thumb, if active { ACCENT } else { ACCENT_DIM });
}

/// 通用横向滑条：轨道居中，带高对比度把手与悬停/禁用反馈。
pub fn slider(out: &mut DrawList, track: Rect, fraction: f32, hover: bool, enabled: bool) {
    if track.w <= 0.0 || track.h <= 0.0 {
        return;
    }
    let f = fraction.clamp(0.0, 1.0);
    let rail_h = track.h.min(6.0);
    let rail = Rect::new(track.x, track.y + (track.h - rail_h) / 2.0, track.w, rail_h);
    out.fill(rail, SLOT);
    let fill_c = if !enabled {
        PANEL_LIGHT
    } else if hover {
        ACCENT
    } else {
        ACCENT_DIM
    };
    out.fill(Rect::new(rail.x, rail.y, rail.w * f, rail.h), fill_c);
    out.frame(rail, PANEL_EDGE, 1.0);

    let thumb_w = track.w.min(8.0);
    let thumb_h = track.h.clamp(rail_h, 16.0);
    let cx = rail.x + rail.w * f;
    let max_x = (track.right() - thumb_w).max(track.x);
    let tx = (cx - thumb_w / 2.0).clamp(track.x, max_x);
    let thumb = Rect::new(tx, track.y + (track.h - thumb_h) / 2.0, thumb_w, thumb_h);
    if let Some(p) = out.look.palette().filter(|_| out.look == Look::Light) {
        let edge = if hover && enabled { p.accent } else { p.ink };
        out.fill(thumb, p.button);
        out.frame(thumb, edge, if hover && enabled { 2.0 } else { 1.0 });
    } else {
        let edge = if hover && enabled { ACCENT } else { PANEL_EDGE };
        out.fill(thumb, if enabled { TEXT } else { TEXT_DIM });
        out.frame(thumb, edge, 1.0);
    }
}

/// 通用单行输入框：适配浅/深/经典/原生外观，焦点态绘制细竖光标。
pub fn text_field(
    out: &mut DrawList,
    rect: Rect,
    text: &str,
    placeholder: &str,
    focused: bool,
    hover: bool,
) {
    let bg = match out.look.palette() {
        Some(p) if out.look == Look::Light => p.button,
        _ => SLOT,
    };
    let (border, border_w) = if focused {
        (ACCENT, 2.0)
    } else if hover {
        (ACCENT_DIM, 1.0)
    } else {
        (PANEL_EDGE, 1.0)
    };
    out.fill(rect, bg);
    out.frame(rect, border, border_w);
    let (shown, color) = if text.is_empty() {
        (placeholder, TEXT_DIM)
    } else {
        (text, TEXT)
    };
    let tx = rect.x + 6.0;
    let ty = rect.y + (rect.h - TEXT_SIZE) / 2.0;
    out.text(tx, ty, shown, TEXT_SIZE, color, Align::Left);
    if focused {
        let caret_x = if text.is_empty() {
            tx
        } else {
            tx + super::text_width(text) + 1.0
        };
        let clamped_x = caret_x.min((rect.right() - 4.0).max(rect.x));
        let caret_h = (rect.h - 6.0).max(TEXT_SIZE).min(rect.h);
        out.fill(
            Rect::new(clamped_x, rect.y + (rect.h - caret_h) / 2.0, 1.5, caret_h),
            ACCENT,
        );
    }
}
