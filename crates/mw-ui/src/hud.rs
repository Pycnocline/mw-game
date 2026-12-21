//! 游戏中的常驻界面：快捷栏、经验槽位置、准星、手持物品名。
//!
//! 尺寸按“美术像素”排：一个美术像素是 [`ART`] 个界面单位，界面缩放取整数时
//! 边框和刻度都落在整像素上。生命、饱腹和氧气图标由宿主画在经验槽上方。

use mw_items::player::HOTBAR;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::widgets::durability_bar;
use crate::Data;

/// 一个美术像素的边长，界面单位。
pub const ART: f32 = 2.0;
/// 快捷栏格子边长，格子之间没有缝。
pub const HOTBAR_SLOT: f32 = 20.0 * ART;
/// 经验槽顶端到快捷栏格子顶端的距离。
pub const XP_LIFT: f32 = 8.0 * ART;
/// 经验槽高度。
pub const XP_HEIGHT: f32 = 5.0 * ART;
const XP_SEGMENTS: usize = 18;

const OUTLINE: Color = Color::rgb(0x0b0e11);
const RIM: Color = Color::rgb(0x8b8f99);
const RIM_DARK: Color = Color::rgb(0x44474f);
const WELL_FILL: Color = Color(30, 33, 40, 205);
const BEVEL_LIGHT: Color = Color(214, 218, 228, 110);
const BEVEL_SHADE: Color = Color(0, 0, 0, 120);
const SELECT: Color = Color::rgb(0xf4f1e6);
const SELECT_SHADE: Color = Color::rgb(0xb9b4a4);

pub fn hotbar_rects(size: (f32, f32)) -> Vec<Rect> {
    let x = ((size.0 - HOTBAR_SLOT * HOTBAR as f32) / 2.0).floor();
    let y = size.1 - HOTBAR_SLOT - 4.0 * ART;
    (0..HOTBAR)
        .map(|i| Rect::new(x + i as f32 * HOTBAR_SLOT, y, HOTBAR_SLOT, HOTBAR_SLOT))
        .collect()
}

/// `survival` 为真时在快捷栏上方画经验槽。经验系统还没有，槽是空的，不带数字。
pub fn draw(data: &Data, player: &PlayerInv, size: (f32, f32), survival: bool, out: &mut DrawList) {
    crosshair(size, out);
    let rects = hotbar_rects(size);
    let (first, last) = (rects[0], rects[rects.len() - 1]);
    let row = Rect::new(first.x, first.y, last.right() - first.x, first.h);
    out.frame(row.inset(-2.0 * ART), OUTLINE, ART);
    out.frame(row.inset(-ART), RIM_DARK, ART);
    for (i, r) in rects.iter().enumerate() {
        well(out, *r);
        if let Some(s) = player.inv.get(i) {
            stack(out, data.items, *r, s);
        }
    }
    if let Some(r) = rects.get(player.selected) {
        selection(out, *r);
    }
    if survival {
        xp_groove(out, Rect::new(row.x, row.y - XP_LIFT, row.w, XP_HEIGHT));
    }
    if let Some(s) = player.held() {
        // 生存模式要让过经验槽、生命和氧气两行图标。
        let lift = if survival { 39.0 * ART } else { 12.0 * ART };
        shadowed(
            out,
            (size.0 / 2.0, row.y - lift),
            &crate::i18n::item_def_name(data.items.get(s.item)),
            TEXT_SIZE + 2.0,
            Align::Center,
        );
    }
}

fn crosshair(size: (f32, f32), out: &mut DrawList) {
    let (cx, cy) = (size.0 / 2.0, size.1 / 2.0);
    let color = TEXT.with_alpha(200);
    out.fill(Rect::new(cx - 1.0, cy - 8.0, 2.0, 16.0), color);
    out.fill(Rect::new(cx - 8.0, cy - 1.0, 16.0, 2.0), color);
}

/// 一个凹下去的格子：灰色隔条，上左压暗、下右提亮。
fn well(out: &mut DrawList, r: Rect) {
    out.fill(r, WELL_FILL);
    out.frame(r, RIM, ART);
    let i = r.inset(ART);
    out.fill(Rect::new(i.x, i.y, i.w, ART), BEVEL_SHADE);
    out.fill(Rect::new(i.x, i.y + ART, ART, i.h - ART), BEVEL_SHADE);
    out.fill(
        Rect::new(i.x + ART, i.bottom() - ART, i.w - ART, ART),
        BEVEL_LIGHT,
    );
    out.fill(
        Rect::new(i.right() - ART, i.y + ART, ART, i.h - 2.0 * ART),
        BEVEL_LIGHT,
    );
}

/// 选中框比格子大一圈，亮而粗，压在相邻格子上。
fn selection(out: &mut DrawList, r: Rect) {
    let outer = r.inset(-2.0 * ART);
    out.frame(outer, OUTLINE, ART);
    out.frame(outer.inset(ART), SELECT, ART);
    out.frame(outer.inset(2.0 * ART), SELECT_SHADE, ART);
    out.frame(outer.inset(3.0 * ART), OUTLINE, ART);
}

fn stack(out: &mut DrawList, reg: &ItemRegistry, r: Rect, s: ItemStack) {
    out.item(
        r.inset(2.0 * ART),
        s.item,
        Color::rgb(reg.get(s.item).color),
    );
    durability_bar(out, reg, r.inset(ART), s);
    if s.count > 1 {
        shadowed(
            out,
            (r.right() - 1.5 * ART, r.bottom() - 17.0),
            &s.count.to_string(),
            TEXT_SIZE + 3.0,
            Align::Right,
        );
    }
}

/// 带一个美术像素阴影的字，亮底上也看得清。
fn shadowed(out: &mut DrawList, at: (f32, f32), text: &str, size: f32, align: Align) {
    out.text(
        at.0 + ART / 2.0 + 0.5,
        at.1 + ART / 2.0 + 0.5,
        text,
        size,
        OUTLINE,
        align,
    );
    out.text(at.0, at.1, text, size, TEXT, align);
}

fn xp_groove(out: &mut DrawList, r: Rect) {
    out.fill(r, OUTLINE);
    let inner = r.inset(ART);
    out.fill(inner, Color::rgb(0x1d2b22));
    for i in 1..XP_SEGMENTS {
        // 刻度按美术像素取整，余数分摊到各段，末段不会特别宽。
        let x = (inner.w * i as f32 / XP_SEGMENTS as f32 / ART).round() * ART;
        out.fill(Rect::new(inner.x + x, inner.y, ART, inner.h), OUTLINE);
    }
}
