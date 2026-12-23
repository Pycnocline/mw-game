//! 准星信息卡：看着方块、机器或掉落物时屏幕上方居中的小面板。
//!
//! 第一行是名称，第二行是完整 id 和来源，其余是详细行；左边是物品图标。
//! 内容由游戏层给出，这里只管画。

use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::widgets;
use mw_items::ItemId;

/// 一张信息卡的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookCard {
    /// 左边的物品图标，没有对应物品（例如纯地形方块）时为空。
    pub icon: Option<ItemId>,
    /// 第一行名称，第二行 id 与来源，其余为详细行。
    pub lines: Vec<String>,
}

const ICON: f32 = 28.0;
const LINE: f32 = 16.0;

/// 信息卡占的矩形：屏幕上方居中，过长文本按窄屏安全收束。
pub fn card_rect(card: &LookCard, size: (f32, f32)) -> Rect {
    let text = card
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let sz = if i == 0 { TEXT_SIZE + 3.0 } else { TEXT_SIZE };
            widgets::text_width_at(l, sz)
        })
        .fold(0.0, f32::max);
    let max_w = (size.0 - 16.0).max(ICON + 24.0);
    let w = (text + ICON + 24.0).min(max_w);
    let h = (card.lines.len() as f32 * LINE + 14.0).max(ICON + 14.0);
    Rect::new(((size.0 - w) / 2.0).floor().max(0.0), 10.0, w, h)
}

pub fn draw(card: &LookCard, reg: &mw_items::ItemRegistry, size: (f32, f32), out: &mut DrawList) {
    if card.lines.is_empty() {
        return;
    }
    let r = card_rect(card, size);
    let (bg, border, border_w, title_c, id_c, body_c) = if let Some(p) = out.look.palette() {
        let bw = if out.look.flat() { 1.0 } else { 2.0 };
        (
            p.panel.with_alpha(TIP_BG.3),
            p.accent,
            bw,
            p.ink,
            p.accent,
            p.dim,
        )
    } else {
        (TIP_BG, ACCENT, 1.5, TEXT, ACCENT, TEXT_DIM)
    };
    let look = std::mem::take(&mut out.look);
    out.fill(r, bg);
    out.frame(r, border, border_w);
    if let Some(item) = card.icon {
        let icon = Rect::new(r.x + 8.0, r.y + 8.0, ICON, ICON);
        out.item(icon, item, Color::rgb(reg.get(item).color));
    }
    let x = r.x + 16.0 + ICON;
    for (i, line) in card.lines.iter().enumerate() {
        let (size, color) = match i {
            0 => (TEXT_SIZE + 3.0, title_c),
            1 => (TEXT_SIZE, id_c),
            _ => (TEXT_SIZE, body_c),
        };
        out.plain_text(
            x,
            r.y + 7.0 + i as f32 * LINE,
            line,
            size,
            color,
            Align::Left,
        );
    }
    out.look = look;
}
