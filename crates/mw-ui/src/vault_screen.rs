//! 库网终端页：搜索、栏目、排序、分页浏览库存，点一行取出。
//!
//! 界面不认识库网。它只显示调用方给的 [`VaultRow`]，把玩家的查询条件和取放意图
//! 作为 [`UiAction`] 交出去；外壳重新查询后用 [`VaultScreen::set_rows`] 换上新条目。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

/// 终端显示的一行库存。流体的数量单位是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultRow {
    pub key: u32,
    pub fluid: bool,
    pub name: String,
    pub count: u64,
    pub craftable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultTab {
    Both,
    Items,
    Fluids,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultSort {
    Name,
    Count,
}

/// 玩家当前的查询条件，改变时交给外壳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultQuery {
    pub search: String,
    pub tab: VaultTab,
    pub sort: VaultSort,
    pub descending: bool,
}

const VISIBLE: usize = 10;
const ROW_H: f32 = 20.0;
const WIDTH: f32 = 380.0;
const STACK: u64 = 64;
const BUCKET_ML: u64 = 1_000;

pub struct VaultScreen {
    pub query: VaultQuery,
    rows: Vec<VaultRow>,
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl VaultScreen {
    pub fn new(size: (f32, f32), rows: Vec<VaultRow>) -> Self {
        let h = 28.0 + 26.0 + 8.0 + VISIBLE as f32 * ROW_H + 8.0 + 26.0 + PAD;
        let rect = Rect::new(
            ((size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        Self {
            query: VaultQuery {
                search: String::new(),
                tab: VaultTab::Both,
                sort: VaultSort::Name,
                descending: false,
            },
            rows,
            first: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub fn set_rows(&mut self, rows: Vec<VaultRow>) {
        self.rows = rows;
        self.first = self.first.min(self.rows.len().saturating_sub(VISIBLE));
    }

    pub fn rows(&self) -> &[VaultRow] {
        &self.rows
    }

    fn search_box(&self) -> Rect {
        Rect::new(self.rect.x + PAD, self.rect.y + 28.0, 150.0, 22.0)
    }

    fn tab_buttons(&self) -> [Rect; 3] {
        let x = self.search_box().right() + 6.0;
        [0.0, 1.0, 2.0].map(|i| Rect::new(x + i * 44.0, self.rect.y + 28.0, 42.0, 22.0))
    }

    fn sort_button(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 66.0,
            self.rect.y + 28.0,
            66.0,
            22.0,
        )
    }

    fn row_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 58.0 + i as f32 * ROW_H,
            self.rect.w - 2.0 * PAD,
            ROW_H - 2.0,
        )
    }

    fn put_button(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.bottom() - PAD - 26.0,
            self.rect.w - 2.0 * PAD,
            26.0,
        )
    }

    fn changed(&self) -> Vec<UiAction> {
        vec![UiAction::VaultQuery(self.query.clone())]
    }

    fn click(&mut self, shift: bool, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = (0..VISIBLE).find(|&i| self.row_rect(i).contains(x, y)) {
            let Some(row) = self.rows.get(self.first + i) else {
                return vec![];
            };
            let unit = if row.fluid { BUCKET_ML } else { STACK };
            let amount = match (button, shift) {
                (_, true) => row.count,
                (Button::Right, _) => (unit / 2).max(1),
                _ => unit,
            };
            return vec![UiAction::VaultTake {
                fluid: row.fluid,
                key: row.key,
                amount: amount.min(row.count),
            }];
        }
        if let Some(i) = self.tab_buttons().iter().position(|r| r.contains(x, y)) {
            self.query.tab = [VaultTab::Both, VaultTab::Items, VaultTab::Fluids][i];
            self.first = 0;
            return self.changed();
        }
        if self.sort_button().contains(x, y) {
            if shift {
                self.query.descending = !self.query.descending;
            } else {
                self.query.sort = match self.query.sort {
                    VaultSort::Name => VaultSort::Count,
                    VaultSort::Count => VaultSort::Name,
                };
            }
            return self.changed();
        }
        if self.put_button().contains(x, y) {
            return vec![UiAction::VaultPutHeld];
        }
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => {
                let max = self.rows.len().saturating_sub(VISIBLE);
                self.first = (self.first as i64 + i64::from(d)).clamp(0, max as i64) as usize;
            }
            UiEvent::Char(c) if !c.is_control() && self.query.search.chars().count() < 24 => {
                self.query.search.push(c);
                self.first = 0;
                return self.changed();
            }
            UiEvent::Key(Key::Backspace) => {
                if self.query.search.pop().is_some() {
                    self.first = 0;
                    return self.changed();
                }
            }
            UiEvent::Press { button, shift } if button != Button::Middle => {
                return self.click(shift, button)
            }
            _ => {}
        }
        vec![]
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &crate::i18n::tr("ui.vault.title"));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let sb = self.search_box();
        out.fill(sb, SLOT);
        out.frame(sb, ACCENT_DIM, 1.0);
        let (text, color) = if self.query.search.is_empty() {
            (crate::i18n::tr("ui.vault.search_hint"), TEXT_DIM)
        } else {
            (format!("{}_", self.query.search), TEXT)
        };
        out.text(
            sb.x + 5.0,
            sb.y + 4.0,
            &text,
            TEXT_SIZE + 1.0,
            color,
            Align::Left,
        );
        let tabs = [
            ("ui.vault.tab.all", VaultTab::Both),
            ("ui.vault.tab.items", VaultTab::Items),
            ("ui.vault.tab.fluids", VaultTab::Fluids),
        ];
        for (r, (key, tab)) in self.tab_buttons().iter().zip(tabs) {
            button(
                out,
                *r,
                &crate::i18n::tr(key),
                hover(*r) || self.query.tab == tab,
                true,
            );
        }
        let sort = self.sort_button();
        let label = crate::i18n::tr(match (self.query.sort, self.query.descending) {
            (VaultSort::Name, false) => "ui.vault.sort.name_asc",
            (VaultSort::Name, true) => "ui.vault.sort.name_desc",
            (VaultSort::Count, false) => "ui.vault.sort.count_asc",
            (VaultSort::Count, true) => "ui.vault.sort.count_desc",
        });
        button(out, sort, &label, hover(sort), true);
        for i in 0..VISIBLE {
            let r = self.row_rect(i);
            out.fill(r, if hover(r) { SLOT_HOVER } else { SLOT });
            let Some(row) = self.rows.get(self.first + i) else {
                continue;
            };
            let name = if row.craftable {
                crate::i18n::tr_args("ui.vault.craftable", &[("name", &row.name)])
            } else {
                row.name.clone()
            };
            out.text(r.x + 6.0, r.y + 4.0, &name, TEXT_SIZE, TEXT, Align::Left);
            let count = if row.fluid {
                format!("{} mL", row.count)
            } else {
                row.count.to_string()
            };
            out.text(
                r.right() - 6.0,
                r.y + 4.0,
                &count,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Right,
            );
        }
        let put = self.put_button();
        button(
            out,
            put,
            &crate::i18n::tr("ui.vault.deposit"),
            hover(put),
            true,
        );
    }
}
