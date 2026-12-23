//! 通用小部件的绘制：格子、按钮、量表、悬停提示。

use mw_items::{ItemRegistry, ItemStack};

use crate::draw::{Align, Color, DrawList, Rect};
use crate::pixel::{raised, sunken, RAISED, SUNKEN};
use crate::theme::*;

pub fn panel(out: &mut DrawList, rect: Rect, title: &str) {
    if out.look.palette().is_some() {
        raised(out, rect, RAISED);
    } else {
        out.fill(rect, PANEL);
        out.frame(rect, PANEL_EDGE, 2.0);
        out.frame(rect.inset(2.0), PANEL_LIGHT, 1.0);
    }
    if !title.is_empty() {
        out.text(
            rect.x + PAD,
            rect.y + 6.0,
            title,
            TITLE_SIZE,
            ACCENT,
            Align::Left,
        );
    }
}

/// 物品数量角标，只在多于一件时显示。
pub fn count_label(out: &mut DrawList, rect: Rect, count: u32) {
    if count > 1 {
        let at = (rect.right() - 2.0, rect.bottom() - 13.0);
        count_text(out, at, &count.to_string(), TEXT_SIZE + 1.0);
    }
}

/// 右对齐的格子数量：白字带阴影，深浅两种底上都看得清。
pub(crate) fn count_text(out: &mut DrawList, at: (f32, f32), label: &str, size: f32) {
    if out.look == crate::skin::Look::Light {
        out.text(at.0, at.1, label, size, TEXT, Align::Right);
        return;
    }
    // 四周描深色边，浅灰格子上也看得清。
    let shade = Color::rgb(0x23252b);
    for (dx, dy) in [(1.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0)] {
        out.plain_text(at.0 + dx, at.1 + dy, label, size, shade, Align::Right);
    }
    out.plain_text(at.0, at.1, label, size, TEXT, Align::Right);
}

/// 工具与护甲耐久条：仅在已损耗且未完全损坏时于格子底部绘制。
pub fn durability_bar(out: &mut DrawList, reg: &ItemRegistry, rect: Rect, stack: ItemStack) {
    let Some((rem, max)) = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack))
    else {
        return;
    };
    if max == 0 || rem >= max {
        return;
    }
    let bar = Rect::new(
        rect.x + 4.0,
        rect.bottom() - 4.0,
        (rect.w - 8.0).max(0.0),
        3.0,
    );
    let color = if u64::from(rem) * 2 > u64::from(max) {
        GOOD
    } else if u64::from(rem) * 5 >= u64::from(max) {
        ENERGY
    } else {
        WARN
    };
    let frac = (rem as f32 / max as f32).clamp(0.0, 1.0);
    out.fill(bar, PANEL_EDGE);
    out.fill(Rect::new(bar.x, bar.y, bar.w * frac, bar.h), color);
}

pub fn slot(
    out: &mut DrawList,
    reg: &ItemRegistry,
    rect: Rect,
    stack: Option<ItemStack>,
    hover: bool,
    mark: bool,
) {
    if out.look.palette().is_some() {
        let mut style = SUNKEN;
        if hover {
            style.fill = crate::skin::SLOT_LIT;
        }
        sunken(out, rect, style);
        if mark {
            out.frame(rect, ACCENT, 2.0);
        }
    } else {
        out.fill(rect, if hover { SLOT_HOVER } else { SLOT });
        out.frame(
            rect,
            if mark { ACCENT } else { PANEL_EDGE },
            if mark { 2.0 } else { 1.0 },
        );
    }
    if let Some(s) = stack {
        out.item(rect.inset(5.0), s.item, Color::rgb(reg.get(s.item).color));
        durability_bar(out, reg, rect, s);
        count_label(out, rect, s.count);
    }
}

pub fn button(out: &mut DrawList, rect: Rect, label: &str, hover: bool, enabled: bool) {
    if let Some(p) = out.look.palette() {
        if out.look.flat() {
            out.fill(rect, p.button);
            out.frame(rect, p.border, 1.0);
        } else {
            raised(out, rect, RAISED);
        }
        if hover && enabled {
            out.frame(rect.inset(2.0), Color::rgb(0x5a6bc0), 2.0);
        }
    } else {
        out.fill(rect, if hover && enabled { PANEL_LIGHT } else { SLOT });
        out.frame(
            rect,
            if hover && enabled { ACCENT } else { PANEL_EDGE },
            2.0,
        );
    }
    let color = if enabled { TEXT } else { TEXT_DIM };
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0,
        label,
        TITLE_SIZE,
        color,
        Align::Center,
    );
}

/// 横向量表：0 至 1 的填充比例，颜色由调用方给出。
pub fn bar(out: &mut DrawList, rect: Rect, fraction: f32, color: Color) {
    out.fill(rect, SLOT);
    let f = fraction.clamp(0.0, 1.0);
    out.fill(Rect::new(rect.x, rect.y, rect.w * f, rect.h), color);
    out.frame(rect, PANEL_EDGE, 1.0);
}

/// 竖向量表，从下往上填充。
pub fn vbar(out: &mut DrawList, rect: Rect, fraction: f32, color: Color) {
    out.fill(rect, SLOT);
    let h = rect.h * fraction.clamp(0.0, 1.0);
    out.fill(Rect::new(rect.x, rect.bottom() - h, rect.w, h), color);
    out.frame(rect, PANEL_EDGE, 1.0);
}

/// 鼠标旁的名称提示，右下角放不下时翻到左上。
pub fn tooltip(out: &mut DrawList, text: &str, x: f32, y: f32, screen: (f32, f32)) {
    tooltip_lines(out, &[text], x, y, screen);
}

/// 多行的鼠标提示，第一行是标题，其余行颜色淡一些。
pub fn tooltip_lines(out: &mut DrawList, lines: &[&str], x: f32, y: f32, screen: (f32, f32)) {
    let width = |t: &str| {
        t.chars()
            .map(|c| if c.is_ascii() { 7.0 } else { 13.0 })
            .sum::<f32>()
    };
    let w = lines.iter().map(|l| width(l)).fold(0.0, f32::max) + 12.0;
    let h = 8.0 + 16.0 * lines.len() as f32;
    let tx = if x + 14.0 + w > screen.0 {
        (x - 14.0 - w).max(0.0)
    } else {
        x + 14.0
    };
    let ty = if y + 14.0 + h > screen.1 {
        (y - 14.0 - h).max(0.0)
    } else {
        y + 14.0
    };
    let r = Rect::new(tx, ty, w, h);
    let look = std::mem::take(&mut out.look);
    out.fill(r, Color(24, 8, 32, 240));
    out.frame(r.inset(1.0), Color::rgb(0x4a1d8f), 2.0);
    for (i, line) in lines.iter().enumerate() {
        let color = if i == 0 { TEXT } else { Color::rgb(0x8a86ff) };
        out.plain_text(
            tx + 6.0,
            ty + 4.0 + 16.0 * i as f32,
            *line,
            TEXT_SIZE,
            color,
            Align::Left,
        );
    }
    out.look = look;
}

/// 把 `cols × rows` 个格子排成网格，返回行优先的格子矩形。
pub fn grid_rects(x: f32, y: f32, cols: usize, rows: usize) -> Vec<Rect> {
    let step = SLOT_SIZE + SLOT_GAP;
    (0..cols * rows)
        .map(|i| {
            Rect::new(
                x + (i % cols) as f32 * step,
                y + (i / cols) as f32 * step,
                SLOT_SIZE,
                SLOT_SIZE,
            )
        })
        .collect()
}

pub fn grid_width(cols: usize) -> f32 {
    cols as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP
}

/// 在目标矩形内绘制手柄/键盘网格焦点高亮框（不越出矩形边界）。
pub fn draw_focus_ring(out: &mut DrawList, rect: Rect) {
    out.frame(rect, ACCENT, 2.0);
    out.frame(rect.inset(2.0), TEXT, 1.0);
}

/// 同步网格尺寸并按方向步进焦点，返回新下标。供背包、创造栏、库网终端与设置页共用。
pub fn nav_grid(
    focus: &mut crate::keybinds::gamepad::GridFocus,
    cols: usize,
    len: usize,
    wrap: bool,
    dir: crate::keybinds::gamepad::NavDir,
) -> usize {
    focus.cols = cols;
    focus.len = len;
    focus.wrap = wrap;
    focus.move_dir(dir)
}
