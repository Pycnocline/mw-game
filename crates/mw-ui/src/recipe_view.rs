//! 配方查询页：搜索物品，查看“怎么做”和“能用来做什么”。
//! 搜索框打开时，客户端把打字作为 `Char` 和 `Backspace` 送入，不触发其他按键动作。

use mw_items::lookup::{how_to_make, search, used_for};
use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, grid_rects, grid_width, panel, slot};
use crate::Data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    HowToMake,
    UsedFor,
    /// 生产流程图：点了就叠加打开，本页只留一句提示。
    Tree,
}

const COLS: usize = 6;
const ROWS: usize = 7;

pub struct RecipeScreen {
    pub query: String,
    pub selected: Option<ItemId>,
    pub mode: Mode,
    pub page: usize,
    /// 机器等级资料。
    pub(crate) book: std::rc::Rc<mw_items::StationBook>,
    results: Vec<ItemId>,
    /// 等 `Ui` 取走去打开流程图的物品。
    flow: Option<ItemId>,
    scroll: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl RecipeScreen {
    pub fn new(size: (f32, f32), reg: &ItemRegistry) -> Self {
        let (w, h) = (
            grid_width(COLS) + 330.0 + 3.0 * PAD,
            28.0 + 30.0 + ROWS as f32 * (SLOT_SIZE + SLOT_GAP) + PAD + 4.0,
        );
        Self {
            query: String::new(),
            selected: None,
            mode: Mode::HowToMake,
            page: 0,
            book: Default::default(),
            results: search(reg, ""),
            flow: None,
            scroll: 0,
            rect: Rect::new(
                ((size.0 - w) / 2.0).floor(),
                ((size.1 - h) / 2.0).floor(),
                w,
                h,
            ),
            size,
            pointer: (0.0, 0.0),
        }
    }

    /// 直接跳到某个物品，例如在背包里对物品按查询键。
    pub fn show(&mut self, item: ItemId, mode: Mode) {
        self.selected = Some(item);
        self.mode = mode;
        self.page = 0;
    }

    pub(crate) fn take_flow(&mut self) -> Option<ItemId> {
        self.flow.take()
    }

    fn cells(&self) -> Vec<(Rect, ItemId)> {
        let rects = grid_rects(self.rect.x + PAD, self.rect.y + 58.0, COLS, ROWS);
        let first = self.scroll * COLS;
        rects
            .into_iter()
            .zip(self.results.iter().skip(first).copied())
            .collect()
    }

    fn tab(&self, i: usize) -> Rect {
        let x = self.rect.x + grid_width(COLS) + 2.0 * PAD;
        Rect::new(x + i as f32 * 108.0, self.rect.y + 28.0, 102.0, 24.0)
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data) -> Vec<UiAction> {
        let rows = self.results.len().div_ceil(COLS).saturating_sub(ROWS);
        match *ev {
            UiEvent::Key(Key::Escape | Key::Recipes) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Char(c) if !c.is_control() => self.requery(data.items, |q| q.push(c)),
            UiEvent::Key(Key::Backspace) => self.requery(data.items, |q| {
                q.pop();
            }),
            UiEvent::Key(Key::Tab) => self.flip(),
            UiEvent::Key(Key::Left) => self.page = self.page.saturating_sub(1),
            UiEvent::Key(Key::Right) => self.page += 1,
            UiEvent::Scroll(d) => {
                self.scroll = (self.scroll as i32 + d).clamp(0, rows as i32) as usize
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if let Some(&(_, id)) = self.cells().iter().find(|(r, _)| r.contains(x, y)) {
                    self.show(id, self.mode);
                    if self.mode == Mode::Tree {
                        self.flow = Some(id);
                    }
                } else if self.tab(0).contains(x, y) {
                    (self.mode, self.page) = (Mode::HowToMake, 0);
                } else if self.tab(1).contains(x, y) {
                    (self.mode, self.page) = (Mode::UsedFor, 0);
                } else if self.tab(2).contains(x, y) {
                    (self.mode, self.page) = (Mode::Tree, 0);
                    self.flow = self.selected;
                }
            }
            _ => {}
        }
        vec![]
    }

    fn flip(&mut self) {
        self.mode = match self.mode {
            Mode::HowToMake => Mode::UsedFor,
            Mode::UsedFor => Mode::Tree,
            Mode::Tree => Mode::HowToMake,
        };
        self.page = 0;
    }

    fn requery(&mut self, reg: &ItemRegistry, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.results = search(reg, &self.query);
        self.scroll = 0;
    }

    pub fn draw(&self, data: &Data, inv: &Inventory, out: &mut DrawList) {
        let reg = data.items;
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &crate::i18n::tr("ui.recipe.title"));
        let search_box = Rect::new(
            self.rect.x + PAD,
            self.rect.y + 28.0,
            grid_width(COLS),
            24.0,
        );
        out.fill(search_box, SLOT);
        out.frame(search_box, PANEL_EDGE, 1.0);
        let hint = crate::i18n::tr("ui.recipe.search_hint");
        let (text, color) = if self.query.is_empty() {
            (hint.as_str(), TEXT_DIM)
        } else {
            (self.query.as_str(), TEXT)
        };
        out.text(
            search_box.x + 6.0,
            search_box.y + 6.0,
            text,
            TEXT_SIZE,
            color,
            Align::Left,
        );
        for (r, id) in self.cells() {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            slot(
                out,
                reg,
                r,
                Some(ItemStack::new(id, 1)),
                hover,
                self.selected == Some(id),
            );
        }
        for (i, key) in [
            "ui.recipe.tab.how",
            "ui.recipe.tab.used",
            "ui.recipe.tab.tree",
        ]
        .iter()
        .enumerate()
        {
            let on = i == self.mode as usize;
            let t = self.tab(i);
            button(
                out,
                t,
                &crate::i18n::tr(key),
                on || t.contains(self.pointer.0, self.pointer.1),
                true,
            );
        }
        let Some(item) = self.selected else {
            out.text(
                self.rect.x + grid_width(COLS) + 2.0 * PAD,
                self.rect.y + 70.0,
                crate::i18n::tr("ui.recipe.pick_hint"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        };
        let x = self.rect.x + grid_width(COLS) + 2.0 * PAD;
        if self.mode == Mode::Tree {
            out.text(
                x,
                self.rect.y + 62.0,
                crate::i18n::item_def_name(reg.get(item)),
                TITLE_SIZE,
                TEXT,
                Align::Left,
            );
            out.text(
                x,
                self.rect.y + 90.0,
                crate::i18n::tr("ui.recipe.tree.open"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        }
        let list = if self.mode == Mode::HowToMake {
            how_to_make(data.recipes, item, inv)
        } else {
            used_for(data.recipes, item, inv)
        };
        out.text(
            x,
            self.rect.y + 62.0,
            crate::i18n::item_def_name(reg.get(item)),
            TITLE_SIZE,
            TEXT,
            Align::Left,
        );
        if list.is_empty() {
            out.text(
                x,
                self.rect.y + 90.0,
                crate::i18n::tr("ui.recipe.none"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        }
        let page = self.page.min(list.len() - 1);
        out.text(
            self.rect.right() - PAD,
            self.rect.y + 62.0,
            crate::i18n::tr_args(
                "ui.recipe.page",
                &[
                    ("page", &(page + 1).to_string()),
                    ("total", &list.len().to_string()),
                ],
            ),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Right,
        );
        let (recipe, avail) = &list[page];
        crate::recipe_card::draw(
            out,
            reg,
            recipe,
            avail,
            self.book.tier(&recipe.station),
            x,
            self.rect.y + 90.0,
            self.rect.right() - PAD,
        );
    }
}
