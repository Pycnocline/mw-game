//! 物品名单页：分拣管每个出口一份白名单，入口过滤也用它。
//!
//! 界面不认识物流包。它拿到若干行名单和一排候选物品，玩家点候选加进选中的那一行，
//! 点名单里的物品取消，点“应用”时返回 [`ListChoice`]，外壳再把它翻译成自己的设置。
//! 名单里放的是物品种类，不消耗背包里的东西。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, grid_rects, grid_width, panel, slot};
use mw_items::{ItemId, ItemRegistry, ItemStack};

/// 一行名单：左边的名字和已选物品。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    pub label: String,
    pub items: Vec<ItemId>,
}

/// 玩家点了“应用”之后的各行名单，顺序与打开时的行一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListChoice {
    pub rows: Vec<Vec<ItemId>>,
}

const COLS: usize = 9;
const LABEL_W: f32 = 80.0;
const ROW_H: f32 = SLOT_SIZE + SLOT_GAP + 4.0;

pub struct ListScreen {
    rows: Vec<ListRow>,
    candidates: Vec<ItemId>,
    cap: usize,
    selected: usize,
    title: String,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl ListScreen {
    /// `cap` 是一行至多放几项；`candidates` 是可加进名单的物品种类（外壳通常给背包里有的）。
    pub fn new(
        size: (f32, f32),
        title: String,
        rows: Vec<ListRow>,
        candidates: Vec<ItemId>,
        cap: usize,
    ) -> Self {
        let cand_rows = candidates.len().div_ceil(COLS).clamp(1, 4);
        let step = SLOT_SIZE + SLOT_GAP;
        let w = grid_width(COLS).max(LABEL_W + cap as f32 * step) + 2.0 * PAD;
        let h =
            28.0 + rows.len() as f32 * ROW_H + 22.0 + cand_rows as f32 * step + 12.0 + 30.0 + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let mut screen = Self {
            rows,
            candidates,
            cap,
            selected: 0,
            title,
            rect,
            size,
            pointer: (0.0, 0.0),
        };
        for r in &mut screen.rows {
            r.items.truncate(cap);
        }
        screen
    }

    fn row_y(&self, row: usize) -> f32 {
        self.rect.y + 28.0 + row as f32 * ROW_H
    }

    fn chips(&self, row: usize) -> Vec<Rect> {
        let step = SLOT_SIZE + SLOT_GAP;
        (0..self.rows[row].items.len())
            .map(|i| {
                Rect::new(
                    self.rect.x + PAD + LABEL_W + i as f32 * step,
                    self.row_y(row),
                    SLOT_SIZE,
                    SLOT_SIZE,
                )
            })
            .collect()
    }

    fn row_label(&self, row: usize) -> Rect {
        Rect::new(self.rect.x + PAD, self.row_y(row), LABEL_W - 4.0, SLOT_SIZE)
    }

    fn candidate_cells(&self) -> Vec<Rect> {
        let y = self.row_y(self.rows.len()) + 22.0;
        let mut cells = grid_rects(
            self.rect.x + PAD,
            y,
            COLS,
            self.candidates.len().div_ceil(COLS),
        );
        cells.truncate(self.candidates.len());
        cells
    }

    fn buttons(&self) -> (Rect, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let half = (self.rect.w - 3.0 * PAD) / 2.0;
        (
            Rect::new(self.rect.x + PAD, y, half, 26.0),
            Rect::new(self.rect.x + 2.0 * PAD + half, y, half, 26.0),
        )
    }

    fn apply(&self) -> Vec<UiAction> {
        let rows = self.rows.iter().map(|r| r.items.clone()).collect();
        vec![UiAction::ApplyLists(ListChoice { rows }), UiAction::Closed]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => return vec![UiAction::Closed],
            UiEvent::Key(Key::Enter) => return self.apply(),
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.click(),
            _ => {}
        }
        vec![]
    }

    fn click(&mut self) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        for row in 0..self.rows.len() {
            if self.row_label(row).contains(x, y) {
                self.selected = row;
            } else if let Some(i) = self.chips(row).iter().position(|r| r.contains(x, y)) {
                self.rows[row].items.remove(i);
                self.selected = row;
            }
        }
        if let Some(i) = self.candidate_cells().iter().position(|r| r.contains(x, y)) {
            let item = self.candidates[i];
            let row = &mut self.rows[self.selected].items;
            if !row.contains(&item) && row.len() < self.cap {
                row.push(item);
            }
        } else if self.buttons().0.contains(x, y) {
            return self.apply();
        } else if self.buttons().1.contains(x, y) {
            return vec![UiAction::Closed];
        }
        vec![]
    }

    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let stack = |id: ItemId| Some(ItemStack::new(id, 1));
        for (n, row) in self.rows.iter().enumerate() {
            let label = self.row_label(n);
            let on = n == self.selected;
            out.fill(label, if hover(label) { SLOT_HOVER } else { SLOT });
            out.frame(
                label,
                if on { ACCENT } else { PANEL_EDGE },
                if on { 2.0 } else { 1.0 },
            );
            out.text(
                label.x + 6.0,
                label.y + 11.0,
                &row.label,
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            for (r, &id) in self.chips(n).into_iter().zip(&row.items) {
                slot(out, reg, r, stack(id), hover(r), false);
            }
        }
        out.text(
            self.rect.x + PAD,
            self.row_y(self.rows.len()) + 4.0,
            crate::i18n::tr("ui.list.candidates"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        for (r, &id) in self.candidate_cells().into_iter().zip(&self.candidates) {
            let taken = self.rows[self.selected].items.contains(&id);
            slot(out, reg, r, stack(id), hover(r), taken);
        }
        let (apply, cancel) = self.buttons();
        button(
            out,
            apply,
            &crate::i18n::tr("ui.label.apply"),
            hover(apply),
            true,
        );
        button(
            out,
            cancel,
            &crate::i18n::tr("ui.label.cancel"),
            hover(cancel),
            true,
        );
    }
}
