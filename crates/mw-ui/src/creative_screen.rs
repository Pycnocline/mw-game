//! 创造物品栏：分类标签页加搜索框，网格里是全部已登记物品，下方是快捷栏和垃圾格。
//! “背包”标签换成普通的背包页（合成格、背带槽等），标签条两边一致。
//!
//! 操作：左键拿一整组到光标（光标上有东西就删掉），右键一件一件加，中键取满，
//! Shift+左键直接放进背包，点快捷栏格放下或拿起，点垃圾格删掉光标上的物品。

use mw_items::lookup::search;
use mw_items::{Category, ItemId, ItemRegistry, ItemStack, PlayerInv};

use crate::action::UiAction;
use crate::creative_ops::{click_hotbar, full};
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::InventoryScreen;
use crate::pack_ui::UiScope;
use crate::theme::*;
use crate::widgets::{button, grid_rects, grid_width};
use crate::Data;

const COLS: usize = 9;
const ROWS: usize = 4;
const TAB_W: f32 = 50.0;
const STEP: f32 = SLOT_SIZE + SLOT_GAP;

pub struct CreativeScreen {
    pub tab: usize,
    pub query: String,
    /// 搜索框是否在输入：点一下搜索框才进入，点别处退出。
    pub focused: bool,
    pub(crate) scroll: usize,
    /// 正在拖动滚动条。
    pub(crate) dragging: bool,
    pub(crate) results: Vec<ItemId>,
    tabs: Vec<(String, Option<Category>)>,
    inner: InventoryScreen,
    pub(crate) size: (f32, f32),
    pub(crate) pointer: (f32, f32),
}

impl CreativeScreen {
    pub fn new(size: (f32, f32), reg: &ItemRegistry) -> Self {
        Self::with_tabs(size, reg, &UiScope::base_tabs())
    }

    /// 用宿主登记的分类标签创建创造物品栏；末项固定视为“背包”标签。
    pub fn with_tabs(
        size: (f32, f32),
        reg: &ItemRegistry,
        tabs: &[(String, Option<Category>)],
    ) -> Self {
        let tabs = if tabs.is_empty() {
            UiScope::base_tabs()
        } else {
            tabs.to_vec()
        };
        let mut s = Self {
            tab: 0,
            query: String::new(),
            focused: false,
            scroll: 0,
            dragging: false,
            results: Vec::new(),
            tabs,
            inner: InventoryScreen::new(size, 2),
            size,
            pointer: (0.0, 0.0),
        };
        s.requery(reg);
        s
    }

    /// 当前可见标签名称，末项为“背包”。
    pub fn tab_names(&self) -> Vec<&str> {
        self.tabs.iter().map(|(n, _)| n.as_str()).collect()
    }

    fn bag(&self) -> usize {
        self.tabs.len().saturating_sub(1)
    }

    fn requery(&mut self, reg: &ItemRegistry) {
        let cat = self.tabs[self.tab.min(self.bag())].1;
        self.results = search(reg, &self.query)
            .into_iter()
            .filter(|&i| cat.is_none_or(|c| reg.get(i).category == c))
            .collect();
        self.scroll = 0;
        self.dragging = false;
    }

    /// 创造页面板的位置。
    pub(crate) fn rect(&self) -> Rect {
        // 右边一列放滚动条和垃圾格，不压在快捷栏上。
        let w = (grid_width(COLS) + 2.0 * PAD + 8.0 + SLOT_SIZE)
            .max(60.0 + self.tabs.len() as f32 * TAB_W);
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
        let x = panel.right() - PAD - self.tabs.len() as f32 * TAB_W;
        (0..self.tabs.len())
            .map(|i| Rect::new(x + i as f32 * TAB_W, panel.y + 5.0, TAB_W - 4.0, 20.0))
            .collect()
    }

    fn panel_of(&self, data: &Data, player: &PlayerInv) -> Rect {
        if self.tab == self.bag() {
            self.inner.current_layout(data.items, player).rect
        } else {
            self.rect()
        }
    }

    pub(crate) fn cells(&self, r: Rect) -> Vec<(Rect, ItemId)> {
        let x = r.x + PAD;
        grid_rects(x, r.y + 58.0, COLS, ROWS)
            .into_iter()
            .zip(self.results.iter().skip(self.scroll * COLS).copied())
            .collect()
    }

    pub(crate) fn hotbar(&self, r: Rect) -> Vec<Rect> {
        let x = r.x + PAD;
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
            if self.dragging {
                self.scroll = self.scroll_at(self.rect(), y);
            }
        }
        if let UiEvent::Release { .. } = ev {
            self.dragging = false;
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
        if self.tab == self.bag() {
            return self.inner.event(ev, data, player);
        }
        let panel = self.rect();
        let rows = self.results.len().div_ceil(COLS).saturating_sub(ROWS);
        match *ev {
            // 输入时 Esc 先清空文字，再按一次退出输入，没在输入时才关闭界面。
            UiEvent::Key(Key::Escape) if self.focused && !self.query.is_empty() => {
                self.query.clear();
                self.requery(reg);
            }
            UiEvent::Key(Key::Escape) if self.focused => self.focused = false,
            UiEvent::Key(Key::Escape | Key::Inventory) => {
                player.cursor.0 = None;
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::PrevPage) if !self.focused => {
                let len = self.tabs.len();
                let next = (self.tab + len - 1) % len;
                return self.switch(next, data, player);
            }
            UiEvent::Key(Key::NextPage) if !self.focused => {
                let next = (self.tab + 1) % self.tabs.len();
                return self.switch(next, data, player);
            }
            UiEvent::Char(c) if self.focused && !c.is_control() => {
                self.query.push(c);
                self.requery(reg);
            }
            UiEvent::Key(Key::Backspace) if self.focused => {
                self.query.pop();
                self.requery(reg);
            }
            UiEvent::Scroll(d) => {
                self.scroll = (self.scroll as i32 + d).clamp(0, rows as i32) as usize
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } if self.bar(panel).contains(self.pointer.0, self.pointer.1) => {
                self.dragging = true;
                self.scroll = self.scroll_at(panel, self.pointer.1);
            }
            UiEvent::Press { button, shift } => self.press(button, shift, panel, reg, player),
            _ => {}
        }
        vec![]
    }

    /// 搜索框开着：字母键作为文字输入，不触发其他快捷键。
    pub fn typing(&self) -> bool {
        self.tab != self.bag() && self.focused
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
        let bag = self.bag();
        if self.tab == bag && tab != bag {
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
        if b == Button::Left {
            self.focused = self.search_rect(panel).contains(x, y);
        }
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
        if self.tab == self.bag() {
            self.inner.draw(data, player, out);
        } else {
            self.draw_creative(reg, player, r, out);
        }
        for (i, t) in self.tab_rects(r).into_iter().enumerate() {
            let on = i == self.tab || t.contains(self.pointer.0, self.pointer.1);
            button(out, t, &crate::i18n::tr(&self.tabs[i].0), on, true);
        }
    }

    /// 关闭时丢掉光标上的物品；“背包”标签里的合成格内容还给背包。
    pub fn close(&mut self, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if self.tab == self.bag() {
            return self.inner.close(data.items, player);
        }
        player.cursor.0 = None;
        Vec::new()
    }
}
