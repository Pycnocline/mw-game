//! 游戏中的常驻界面：快捷栏、准星、手持物品名。

use mw_items::player::HOTBAR;
use mw_items::PlayerInv;

use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{grid_rects, grid_width, slot};
use crate::Data;

pub fn hotbar_rects(size: (f32, f32)) -> Vec<Rect> {
    let x = ((size.0 - grid_width(HOTBAR)) / 2.0).floor();
    grid_rects(x, size.1 - SLOT_SIZE - 10.0, HOTBAR, 1)
}

pub fn draw(data: &Data, player: &PlayerInv, size: (f32, f32), out: &mut DrawList) {
    let (cx, cy) = (size.0 / 2.0, size.1 / 2.0);
    out.fill(
        Rect::new(cx - 1.0, cy - 8.0, 2.0, 16.0),
        TEXT.with_alpha(200),
    );
    out.fill(
        Rect::new(cx - 8.0, cy - 1.0, 16.0, 2.0),
        TEXT.with_alpha(200),
    );
    let rects = hotbar_rects(size);
    for (i, r) in rects.iter().enumerate() {
        slot(
            out,
            data.items,
            *r,
            player.inv.get(i),
            false,
            i == player.selected,
        );
    }
    if let Some(s) = player.held() {
        let r = rects[0];
        out.text(
            cx,
            r.y - 20.0,
            crate::i18n::item_def_name(data.items.get(s.item)),
            TEXT_SIZE + 2.0,
            TEXT,
            Align::Center,
        );
    }
}
