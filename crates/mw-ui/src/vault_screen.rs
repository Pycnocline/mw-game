//! 库网合成终端窗口：钢板外壳里一块物品网格，左侧栏切栏目与排序，顶部搜索，右侧滚动条。
//!
//! 界面不认识库网。它只显示调用方给的 [`VaultRow`]，把玩家的查询条件和取放意图
//! 作为 [`UiAction`] 交出去；外壳重新查询后用 [`VaultScreen::set_rows`] 换上新条目。
//! 点一格取出一组（右键半组、Shift 全部），滚轮按行翻页。

mod craft;
mod draw;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;

/// 终端显示的一格库存。流体的数量单位是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultRow {
    pub key: u32,
    pub fluid: bool,
    pub name: String,
    pub count: u64,
    pub craftable: bool,
}

/// 合成区当前摆放能做出的东西，由外壳按配方和网络库存算出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultPreview {
    pub item: u32,
    pub count: u32,
    /// 网络里的材料够做一份。
    pub ready: bool,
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

/// 网格每行的格数与可见行数。
pub const COLS: usize = 9;
pub const VISIBLE_ROWS: usize = 5;
const CELL: f32 = SLOT_SIZE;
const PITCH: f32 = CELL + 2.0;
const SIDE: f32 = 28.0;
/// 左侧栏按钮放得下两个字。
const SIDE_W: f32 = 44.0;
const BAR_W: f32 = 12.0;
const STACK: u64 = 64;
const BUCKET_ML: u64 = 1_000;
/// 左侧栏里打开订单进度的按钮。
const JOBS_BUTTON: usize = 4;

pub struct VaultScreen {
    pub query: VaultQuery,
    rows: Vec<VaultRow>,
    /// 网格顶端的行号。
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    /// 合成区 3×3 的摆放，只记物品编号，不占真实物品。
    pattern: [Option<u32>; 9],
    /// 中键从网络格里选中的物品，点合成格时放下。
    ghost: Option<u32>,
    preview: Option<VaultPreview>,
}

impl VaultScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    pub fn new(size: (f32, f32), rows: Vec<VaultRow>) -> Self {
        let w = 2.0 * PAD + COLS as f32 * PITCH - 2.0 + 6.0 + BAR_W;
        let h = 58.0 + VISIBLE_ROWS as f32 * PITCH - 2.0 + 8.0 + craft::AREA_H + 26.0 + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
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
            pattern: [None; 9],
            ghost: None,
            preview: None,
        }
    }

    pub fn set_rows(&mut self, rows: Vec<VaultRow>) {
        self.rows = rows;
        self.first = self.first.min(self.max_first());
    }

    pub fn rows(&self) -> &[VaultRow] {
        &self.rows
    }

    fn total_rows(&self) -> usize {
        self.rows.len().div_ceil(COLS)
    }

    fn max_first(&self) -> usize {
        self.total_rows().saturating_sub(VISIBLE_ROWS)
    }

    /// 搜索框。
    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + 100.0,
            self.rect.y + 30.0,
            self.rect.w - 100.0 - PAD,
            22.0,
        )
    }

    /// 左侧栏第 `i` 个按钮：0 栏目、1 排序字段、2 升降序。
    pub fn side_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x - SIDE_W - 6.0,
            self.rect.y + 30.0 + i as f32 * (SIDE + 6.0),
            SIDE_W,
            SIDE,
        )
    }

    /// 可见网格里第 `i` 格（行优先）。
    pub fn cell_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    fn track(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - BAR_W,
            self.rect.y + 58.0,
            BAR_W,
            VISIBLE_ROWS as f32 * PITCH - 2.0,
        )
    }

    /// 底部“存入手持物品”按钮。
    pub fn put_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.bottom() - PAD - 26.0,
            self.rect.w - 2.0 * PAD,
            26.0,
        )
    }

    fn row_at(&self, i: usize) -> Option<&VaultRow> {
        self.rows.get(self.first * COLS + i)
    }

    fn over_craftable(&self) -> bool {
        let (x, y) = self.pointer;
        (0..COLS * VISIBLE_ROWS)
            .find(|&i| self.cell_rect(i).contains(x, y))
            .and_then(|i| self.row_at(i))
            .is_some_and(|r| r.craftable)
    }

    fn changed(&self) -> Vec<UiAction> {
        vec![UiAction::VaultQuery(self.query.clone())]
    }

    fn click(&mut self, shift: bool, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = (0..COLS * VISIBLE_ROWS).find(|&i| self.cell_rect(i).contains(x, y)) {
            let Some(row) = self.row_at(i) else {
                return vec![];
            };
            // 能做的物品：库里没有时点一下下单，有库存时中键下单。
            if row.craftable && (row.count == 0 || button == Button::Middle) {
                return vec![UiAction::OrderOpen { item: row.key }];
            }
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
        if self.side_rect(JOBS_BUTTON).contains(x, y) {
            return vec![UiAction::OrderJobs];
        }
        if let Some(i) = (0..3).find(|&i| self.side_rect(i).contains(x, y)) {
            match i {
                0 => {
                    self.query.tab = match self.query.tab {
                        VaultTab::Both => VaultTab::Items,
                        VaultTab::Items => VaultTab::Fluids,
                        VaultTab::Fluids => VaultTab::Both,
                    }
                }
                1 => {
                    self.query.sort = match self.query.sort {
                        VaultSort::Name => VaultSort::Count,
                        VaultSort::Count => VaultSort::Name,
                    }
                }
                _ => self.query.descending = !self.query.descending,
            }
            self.first = 0;
            return self.changed();
        }
        if let Some(a) = self.craft_click(shift, button) {
            return a;
        }
        let track = self.track();
        if track.contains(x, y) {
            let frac = ((y - track.y) / track.h).clamp(0.0, 1.0);
            self.first = (frac * self.max_first() as f32).round() as usize;
            return vec![];
        }
        if self.put_rect().contains(x, y) {
            return vec![UiAction::VaultPutHeld];
        }
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => {
                let max = self.max_first();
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
            UiEvent::Press {
                button: Button::Middle,
                shift,
            } => {
                if self.over_craftable() {
                    return self.click(shift, Button::Middle);
                }
                self.pick_ghost()
            }
            UiEvent::Press { button, shift } => return self.click(shift, button),
            _ => {}
        }
        vec![]
    }
}
