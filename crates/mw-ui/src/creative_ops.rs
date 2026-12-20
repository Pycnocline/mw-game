//! 创造物品栏的小操作：取满一组、快捷栏格的点击。

use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};

use crate::creative_screen::CreativeScreen;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::Button;
use crate::slot_ops::{
    record, record_palette, KIND_CLICK, PALETTE_FILL, PALETTE_GIVE, PALETTE_LEFT, PALETTE_RIGHT,
    PALETTE_TRASH,
};
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::widgets::{count_label, durability_bar, panel, slot, tooltip};

pub(crate) fn full(reg: &ItemRegistry, item: ItemId) -> ItemStack {
    ItemStack::new(item, reg.max_stack(item))
}

/// 快捷栏格的点击：光标空就拿起，光标有东西同类合并、否则互换；右键放一件或取一半。
pub(crate) fn click_hotbar(reg: &ItemRegistry, p: &mut PlayerInv, i: usize, b: Button) {
    debug_assert!(i < HOTBAR);
    let (slot, cur) = (p.inv.get(i), p.cursor.0);
    match (slot, cur, b) {
        (Some(s), None, Button::Right) => {
            let take = s.count.div_ceil(2);
            p.cursor.0 = Some(s.with_count(take));
            p.inv
                .set(i, (s.count > take).then(|| s.with_count(s.count - take)));
        }
        (None, Some(c), Button::Right) => {
            p.inv.set(i, Some(c.with_count(1)));
            p.cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
        }
        (Some(s), Some(c), _) if s.same_kind(&c) => {
            let room = reg.max_stack(s.item).saturating_sub(s.count).min(c.count);
            p.inv.set(i, Some(s.with_count(s.count + room)));
            p.cursor.0 = (c.count > room).then(|| c.with_count(c.count - room));
        }
        _ => {
            p.inv.set(i, cur);
            p.cursor.0 = slot;
        }
    }
}

/// 滚动条：网格右边一条槽，滑块按可见行数占总行数的比例，可以拖动。
impl CreativeScreen {
    /// 还能往下滚多少行。
    pub(crate) fn max_scroll(&self) -> usize {
        self.results.len().div_ceil(9).saturating_sub(4)
    }

    /// 滚动条的槽，在垃圾格上方同一列。
    pub(crate) fn bar(&self, r: Rect) -> Rect {
        let x = r.right() - PAD - SLOT_SIZE + (SLOT_SIZE - 12.0) / 2.0;
        Rect::new(x, r.y + 58.0, 12.0, 4.0 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP)
    }

    fn thumb(&self, r: Rect) -> Rect {
        let bar = self.bar(r);
        let total = self.results.len().div_ceil(9).max(4);
        let h = (bar.h * 4.0 / total as f32).max(18.0).min(bar.h);
        let frac = match self.max_scroll() {
            0 => 0.0,
            m => self.scroll as f32 / m as f32,
        };
        Rect::new(bar.x, bar.y + (bar.h - h) * frac, bar.w, h)
    }

    /// 鼠标在竖直位置 `y` 时对应的滚动行数。
    pub(crate) fn scroll_at(&self, r: Rect, y: f32) -> usize {
        let bar = self.bar(r);
        let h = self.thumb(r).h;
        let t = ((y - bar.y - h / 2.0) / (bar.h - h).max(1.0)).clamp(0.0, 1.0);
        (t * self.max_scroll() as f32).round() as usize
    }

    pub(crate) fn draw_bar(&self, out: &mut DrawList, r: Rect) {
        out.fill(self.bar(r), SLOT);
        let thumb = self.thumb(r);
        let lit = self.dragging || thumb.contains(self.pointer.0, self.pointer.1);
        out.fill(thumb, if lit { ACCENT } else { ACCENT_DIM });
    }
}

/// 创造页本体的绘制：搜索框、网格、快捷栏、滚动条、垃圾格和光标。
impl CreativeScreen {
    /// 搜索框的位置。
    pub(crate) fn search_rect(&self, r: Rect) -> Rect {
        Rect::new(r.x + PAD, r.y + 30.0, r.w - 2.0 * PAD, 22.0)
    }

    pub(crate) fn draw_creative(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        r: Rect,
        out: &mut DrawList,
    ) {
        let (px, py) = self.pointer;
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, r, &crate::i18n::tr("ui.creative.title"));
        let search = self.search_rect(r);
        out.fill(search, SLOT);
        out.frame(search, if self.focused { ACCENT } else { ACCENT_DIM }, 1.0);
        // 搜索框始终有焦点：没有文字时给提示，有文字时末尾画光标。
        let (text, color) = match self.query.is_empty() {
            true if self.focused => ("|".to_string(), TEXT),
            true => (crate::i18n::tr("ui.creative.search_hint"), TEXT_DIM),
            false if self.focused => (format!("{}|", self.query), TEXT),
            false => (self.query.clone(), TEXT),
        };
        out.text(
            search.x + 6.0,
            search.y + 5.0,
            text,
            TEXT_SIZE,
            color,
            Align::Left,
        );
        let mut hint = None;
        for (cell, item) in self.cells(r) {
            let hover = cell.contains(px, py);
            slot(out, reg, cell, Some(ItemStack::new(item, 1)), hover, false);
            if hover {
                hint = Some(crate::i18n::item_def_name(reg.get(item)));
            }
        }
        for (i, cell) in self.hotbar(r).into_iter().enumerate() {
            let s = player.inv.get(i);
            let hover = cell.contains(px, py);
            slot(out, reg, cell, s, hover, i == player.selected);
            if hover {
                hint = s.map(|s| crate::i18n::item_def_name(reg.get(s.item)));
            }
        }
        self.draw_bar(out, r);
        let t = self.trash(r);
        slot(out, reg, t, None, t.contains(px, py), false);
        out.text(
            t.x + t.w / 2.0,
            t.y + 10.0,
            crate::i18n::tr("ui.creative.trash"),
            TITLE_SIZE,
            WARN,
            Align::Center,
        );
        if let Some(c) = player.cursor.0 {
            let cr = Rect::new(px - 14.0, py - 14.0, 28.0, 28.0);
            out.item(cr, c.item, Color::rgb(reg.get(c.item).color));
            durability_bar(out, reg, cr.inset(-4.0), c);
            count_label(out, cr.inset(-6.0), c.count);
        } else if let Some(h) = hint {
            tooltip(out, &h, px, py, self.size);
        }
    }
}

/// 位置查询，供测试和提示定位。
impl CreativeScreen {
    /// 第 `i` 个结果格的位置（当前滚动位置下），供测试和提示定位。
    pub fn result_cell(&self, i: usize) -> Option<Rect> {
        self.cells(self.rect()).get(i).map(|c| c.0)
    }

    /// 第 `i` 个快捷栏格的位置。
    pub fn hotbar_cell(&self, i: usize) -> Rect {
        self.hotbar(self.rect())[i]
    }

    pub fn trash_cell(&self) -> Rect {
        self.trash(self.rect())
    }

    /// 第 `i` 个标签的位置（创造页状态下）。
    /// 搜索框的位置，测试和外壳用。
    pub fn search_box(&self) -> Rect {
        self.search_rect(self.rect())
    }

    pub fn tab_rect(&self, i: usize) -> Rect {
        self.tab_rects(self.rect())[i]
    }

    /// 滚动条槽的位置。
    pub fn bar_rect(&self) -> Rect {
        self.bar(self.rect())
    }

    /// 当前滚动了几行。
    pub fn scrolled(&self) -> usize {
        self.scroll
    }

    /// 当前标签下的物品。
    pub fn shown(&self) -> &[ItemId] {
        &self.results
    }
}

impl CreativeScreen {
    /// 创造页里一次按下：照常在本地预测，同时记一条物品栏操作，见 `crate::slot_ops`。
    pub(crate) fn press(
        &mut self,
        b: Button,
        shift: bool,
        panel: Rect,
        reg: &ItemRegistry,
        p: &mut PlayerInv,
    ) {
        let (x, y) = self.pointer;
        if b == Button::Left {
            self.focused = self.search_rect(panel).contains(x, y);
        }
        if let Some(item) = self.item_at(panel) {
            let code = match (b, shift) {
                (Button::Left, true) => PALETTE_GIVE,
                (Button::Left, _) => PALETTE_LEFT,
                (Button::Middle, _) => PALETTE_FILL,
                (Button::Right, _) => PALETTE_RIGHT,
            };
            record_palette(&mut self.ops, item.0, code);
            match (b, shift) {
                (Button::Left, true) => {
                    p.give(reg, full(reg, item));
                }
                (Button::Left, false) if p.cursor.0.is_some() => p.cursor.0 = None,
                (Button::Left | Button::Middle, _) => p.cursor.0 = Some(full(reg, item)),
                (Button::Right, _) => {
                    let n = p.cursor.0.filter(|c| c.item == item).map_or(0, |c| c.count);
                    let n = (n + 1).min(reg.max_stack(item));
                    p.cursor.0 = Some(ItemStack::new(item, n));
                }
            }
        } else if self.trash(panel).contains(x, y) {
            record_palette(&mut self.ops, 0, PALETTE_TRASH);
            p.cursor.0 = None;
        } else if let Some(i) = self.hotbar(panel).iter().position(|r| r.contains(x, y)) {
            let at = Target {
                region: Region::Player,
                index: i,
            };
            record(
                &mut self.ops,
                at,
                KIND_CLICK,
                0,
                u8::from(b == Button::Right),
            );
            click_hotbar(reg, p, i, b);
        }
    }
}
