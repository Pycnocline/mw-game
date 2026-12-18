//! 创造物品栏：分类标签页加搜索框，网格里是全部已登记物品，下方是快捷栏和垃圾格。
//! “背包”标签换成普通的背包页（合成格、背带槽等），标签条两边一致。
//!
//! 操作：左键拿一整组到光标（光标上有东西就删掉），右键一件一件加，中键取满，
//! Shift+左键直接放进背包，点快捷栏格放下或拿起，点垃圾格删掉光标上的物品。

use mw_items::lookup::search;
use mw_items::{Category, ItemId, ItemRegistry, ItemStack, PlayerInv};

use crate::action::UiAction;
use crate::creative_ops::{click_hotbar, full};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::InventoryScreen;
use crate::theme::*;
use crate::widgets::{button, count_label, grid_rects, grid_width, panel, slot, tooltip};
use crate::Data;

const COLS: usize = 9;
const ROWS: usize = 4;
const TAB_W: f32 = 50.0;
const STEP: f32 = SLOT_SIZE + SLOT_GAP;

/// 标签：名称和对应的物品类别（`None` 为全部）。最后一个是“背包”。
const TABS: [(&str, Option<Category>); 7] = [
    ("全部", None),
    ("方块", Some(Category::Block)),
    ("机器", Some(Category::Device)),
    ("工具", Some(Category::Tool)),
    ("材料", Some(Category::Material)),
    ("其他", Some(Category::Other)),
    ("背包", None),
];
const BAG: usize = TABS.len() - 1;

pub struct CreativeScreen {
    pub tab: usize,
    pub query: String,
    scroll: usize,
    pub(crate) results: Vec<ItemId>,
    inner: InventoryScreen,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl CreativeScreen {
    pub fn new(size: (f32, f32), reg: &ItemRegistry) -> Self {
        let mut s = Self {
            tab: 0,
            query: String::new(),
            scroll: 0,
            results: Vec::new(),
            inner: InventoryScreen::new(size, 2),
            size,
            pointer: (0.0, 0.0),
        };
        s.requery(reg);
        s
    }

    fn requery(&mut self, reg: &ItemRegistry) {
        let cat = TABS[self.tab.min(BAG)].1;
        self.results = search(reg, &self.query)
            .into_iter()
            .filter(|&i| cat.is_none_or(|c| reg.get(i).category == c))
            .collect();
        self.scroll = 0;
    }

    /// 创造页面板的位置。
    pub(crate) fn rect(&self) -> Rect {
        let w = (grid_width(COLS) + 2.0 * PAD).max(60.0 + TABS.len() as f32 * TAB_W);
        let h = 58.0 + ROWS as f32 * STEP + 10.0 + SLOT_SIZE + PAD + 4.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    /// 标签条的位置：贴着当前面板右上角的标题行。
    pub(crate) fn tab_rects(&self, panel: Rect) -> Vec<Rect> {
        let x = panel.right() - PAD - TABS.len() as f32 * TAB_W;
        (0..TABS.len())
            .map(|i| Rect::new(x + i as f32 * TAB_W, panel.y + 5.0, TAB_W - 4.0, 20.0))
            .collect()
    }

    fn panel_of(&self, data: &Data, player: &PlayerInv) -> Rect {
        if self.tab == BAG {
            self.inner.current_layout(data.items, player).rect
        } else {
            self.rect()
        }
    }

    pub(crate) fn cells(&self, r: Rect) -> Vec<(Rect, ItemId)> {
        let x = r.x + (r.w - grid_width(COLS)) / 2.0;
        grid_rects(x, r.y + 58.0, COLS, ROWS)
            .into_iter()
            .zip(self.results.iter().skip(self.scroll * COLS).copied())
            .collect()
    }

    pub(crate) fn hotbar(&self, r: Rect) -> Vec<Rect> {
        let x = r.x + (r.w - grid_width(COLS)) / 2.0;
        grid_rects(x, r.y + 58.0 + ROWS as f32 * STEP + 10.0, COLS, 1)
    }

    pub(crate) fn trash(&self, r: Rect) -> Rect {
        let y = r.y + 58.0 + ROWS as f32 * STEP + 10.0;
        Rect::new(r.right() - PAD - SLOT_SIZE, y, SLOT_SIZE, SLOT_SIZE)
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        let reg = data.items;
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
        }
        if let UiEvent::Press {
            button: Button::Left,
            ..
        } = ev
        {
            let panel = self.panel_of(data, player);
            let (x, y) = self.pointer;
            if let Some(i) = self.tab_rects(panel).iter().position(|r| r.contains(x, y)) {
                return self.switch(i, data, player);
            }
        }
        if self.tab == BAG {
            return self.inner.event(ev, data, player);
        }
        let panel = self.rect();
        let rows = self.results.len().div_ceil(COLS).saturating_sub(ROWS);
        match *ev {
            UiEvent::Key(Key::Escape | Key::Inventory) => {
                player.cursor.0 = None;
                return vec![UiAction::Closed];
            }
            UiEvent::Char(c) if !c.is_control() => {
                self.query.push(c);
                self.requery(reg);
            }
            UiEvent::Key(Key::Backspace) => {
                self.query.pop();
                self.requery(reg);
            }
            UiEvent::Scroll(d) => {
                self.scroll = (self.scroll as i32 - d).clamp(0, rows as i32) as usize
            }
            UiEvent::Press { button, shift } => self.press(button, shift, panel, reg, player),
            _ => {}
        }
        vec![]
    }

    /// 搜索框开着：字母键作为文字输入，不触发其他快捷键。
    pub fn typing(&self) -> bool {
        self.tab != BAG
    }

    fn item_at(&self, panel: Rect) -> Option<ItemId> {
        let (x, y) = self.pointer;
        self.cells(panel)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|c| c.1)
    }

    fn switch(&mut self, tab: usize, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if self.tab == BAG && tab != BAG {
            actions = self.inner.close(data.items, player);
        }
        if self.tab != tab {
            self.tab = tab;
            self.requery(data.items);
        }
        actions
    }

    fn press(
        &mut self,
        b: Button,
        shift: bool,
        panel: Rect,
        reg: &ItemRegistry,
        p: &mut PlayerInv,
    ) {
        let (x, y) = self.pointer;
        if let Some(item) = self.item_at(panel) {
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
            p.cursor.0 = None;
        } else if let Some(i) = self.hotbar(panel).iter().position(|r| r.contains(x, y)) {
            click_hotbar(reg, p, i, b);
        }
    }

    pub fn draw(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let reg = data.items;
        let r = self.panel_of(data, player);
        if self.tab == BAG {
            self.inner.draw(data, player, out);
        } else {
            self.draw_creative(reg, player, r, out);
        }
        for (i, t) in self.tab_rects(r).into_iter().enumerate() {
            let on = i == self.tab || t.contains(self.pointer.0, self.pointer.1);
            button(out, t, TABS[i].0, on, true);
        }
    }

    fn draw_creative(&self, reg: &ItemRegistry, player: &PlayerInv, r: Rect, out: &mut DrawList) {
        let (px, py) = self.pointer;
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, r, "创造");
        let search = Rect::new(r.x + PAD, r.y + 30.0, r.w - 2.0 * PAD, 22.0);
        out.fill(search, SLOT);
        out.frame(search, ACCENT_DIM, 1.0);
        let (text, color) = match self.query.is_empty() {
            true => ("输入名称搜索", TEXT_DIM),
            false => (self.query.as_str(), TEXT),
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
                hint = Some(reg.get(item).name.clone());
            }
        }
        for (i, cell) in self.hotbar(r).into_iter().enumerate() {
            let s = player.inv.get(i);
            let hover = cell.contains(px, py);
            slot(out, reg, cell, s, hover, i == player.selected);
            if hover {
                hint = s.map(|s| reg.get(s.item).name.clone());
            }
        }
        let t = self.trash(r);
        slot(out, reg, t, None, t.contains(px, py), false);
        out.text(
            t.x + t.w / 2.0,
            t.y + 10.0,
            "删",
            TITLE_SIZE,
            WARN,
            Align::Center,
        );
        if let Some(c) = player.cursor.0 {
            let cr = Rect::new(px - 14.0, py - 14.0, 28.0, 28.0);
            out.item(cr, c.item, Color::rgb(reg.get(c.item).color));
            count_label(out, cr.inset(-6.0), c.count);
        } else if let Some(h) = hint {
            tooltip(out, &h, px, py, self.size);
        }
    }

    /// 关闭时丢掉光标上的物品；“背包”标签里的合成格内容还给背包。
    pub fn close(&mut self, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if self.tab == BAG {
            return self.inner.close(data.items, player);
        }
        player.cursor.0 = None;
        Vec::new()
    }
}
