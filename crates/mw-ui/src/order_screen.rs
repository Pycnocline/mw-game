//! 下单窗口：选数量、看计划、看订单进度。
//!
//! 界面不认识库网。“下一步”交出 [`UiAction::OrderPlan`]，外壳算好后调 [`OrderScreen::show_plan`]；
//! “开始”交出 [`UiAction::OrderStart`]，之后外壳用 [`OrderScreen::show_jobs`] 换成订单列表。

mod draw;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;

/// 计划里一种物品的账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanLine {
    pub item: u32,
    pub used: u64,
    pub missing: u64,
    pub made: u64,
}

/// 订单列表里的一行。文字由外壳译好。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLine {
    pub id: u64,
    pub item: u32,
    pub qty: u64,
    pub done: u64,
    pub total: u64,
    pub status: String,
    /// 卡住了，状态用警示色。
    pub stuck: bool,
    /// 按钮文字：撤单、放弃或清除。
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderPage {
    Amount,
    Plan { lines: Vec<PlanLine>, ready: bool },
    Jobs(Vec<OrderLine>),
}

/// 一次下单最多的数量。
pub const MAX_ORDER: u64 = 99_999;
/// 加减按钮的步长，上排减、下排加。
const STEPS: [u64; 4] = [1, 10, 100, 1000];
const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 262.0;
const ROW: f32 = 40.0;
pub(crate) const VISIBLE: usize = 4;

pub struct OrderScreen {
    item: u32,
    amount: u64,
    /// 还没敲过数字时，第一个数字替换默认值。
    fresh: bool,
    page: OrderPage,
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl OrderScreen {
    pub fn new(size: (f32, f32), item: u32) -> Self {
        let rect = Rect::new(
            ((size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((size.1 - HEIGHT) / 2.0).floor().max(0.0),
            WIDTH,
            HEIGHT,
        );
        Self {
            item,
            amount: 1,
            fresh: true,
            page: OrderPage::Amount,
            first: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub fn item(&self) -> u32 {
        self.item
    }

    pub fn amount(&self) -> u64 {
        self.amount
    }

    pub fn page(&self) -> &OrderPage {
        &self.page
    }

    pub fn show_plan(&mut self, lines: Vec<PlanLine>, ready: bool) {
        self.page = OrderPage::Plan { lines, ready };
        self.first = 0;
    }

    pub fn show_jobs(&mut self, lines: Vec<OrderLine>) {
        if !matches!(self.page, OrderPage::Jobs(_)) {
            self.first = 0;
        }
        self.page = OrderPage::Jobs(lines);
        self.first = self.first.min(self.max_first());
    }

    fn rows(&self) -> usize {
        match &self.page {
            OrderPage::Amount => 0,
            OrderPage::Plan { lines, .. } => lines.len(),
            OrderPage::Jobs(lines) => lines.len(),
        }
    }

    fn max_first(&self) -> usize {
        self.rows().saturating_sub(VISIBLE)
    }

    pub fn input_rect(&self) -> Rect {
        Rect::new(self.rect.x + 70.0, self.rect.y + 86.0, 200.0, 28.0)
    }

    /// 第 `i` 个加减按钮：0–3 减，4–7 加。
    pub fn step_rect(&self, i: usize) -> Rect {
        let w = (WIDTH - 2.0 * PAD - 3.0 * 6.0) / 4.0;
        let y = if i < 4 { 48.0 } else { 126.0 };
        Rect::new(
            self.rect.x + PAD + (i % 4) as f32 * (w + 6.0),
            self.rect.y + y,
            w,
            26.0,
        )
    }

    /// 底部右侧的主按钮：下一步或开始。
    pub fn confirm_rect(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 120.0,
            self.rect.bottom() - PAD - 26.0,
            120.0,
            26.0,
        )
    }

    /// 数量页上“常备”按钮，在主按钮上方。
    pub fn keep_rect(&self) -> Rect {
        let c = self.confirm_rect();
        Rect::new(c.x, c.y - c.h - 8.0, c.w, c.h)
    }

    /// 底部左侧：取消或返回。
    pub fn back_rect(&self) -> Rect {
        let c = self.confirm_rect();
        Rect::new(self.rect.x + PAD, c.y, c.w, c.h)
    }

    /// 可见第 `row` 行。
    pub fn row_rect(&self, row: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 30.0 + row as f32 * ROW,
            WIDTH - 2.0 * PAD,
            ROW - 4.0,
        )
    }

    /// 订单行右端的按钮。
    pub fn cancel_rect(&self, row: usize) -> Rect {
        let r = self.row_rect(row);
        Rect::new(r.right() - 62.0, r.y + 7.0, 56.0, 22.0)
    }

    fn set_amount(&mut self, n: u64) {
        self.amount = n.clamp(1, MAX_ORDER);
    }

    fn plan_action(&self) -> Vec<UiAction> {
        vec![UiAction::OrderPlan {
            item: self.item,
            qty: self.amount,
        }]
    }

    fn click(&mut self) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        let confirm = self.confirm_rect().contains(x, y);
        let back = self.back_rect().contains(x, y);
        match &self.page {
            OrderPage::Amount => {
                if let Some(i) = (0..8).find(|&i| self.step_rect(i).contains(x, y)) {
                    let step = STEPS[i % 4];
                    let n = if i < 4 {
                        self.amount.saturating_sub(step)
                    } else if self.fresh && step > 1 {
                        // 从默认的 1 加 10 得 10，不得 11。
                        step
                    } else {
                        self.amount + step
                    };
                    self.fresh = false;
                    self.set_amount(n);
                }
                if confirm {
                    return self.plan_action();
                }
                if self.keep_rect().contains(x, y) {
                    return vec![UiAction::OrderKeep {
                        item: self.item,
                        qty: self.amount,
                    }];
                }
                if back {
                    return vec![UiAction::Closed];
                }
            }
            OrderPage::Plan { ready, .. } => {
                if confirm && *ready {
                    return vec![UiAction::OrderStart {
                        item: self.item,
                        qty: self.amount,
                    }];
                }
                if back {
                    self.page = OrderPage::Amount;
                }
            }
            OrderPage::Jobs(lines) => {
                let row = (0..VISIBLE).find(|&r| self.cancel_rect(r).contains(x, y));
                if let Some(line) = row.and_then(|r| lines.get(self.first + r)) {
                    return vec![UiAction::OrderCancel { id: line.id }];
                }
                if back {
                    return vec![UiAction::Closed];
                }
            }
        }
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => {
                let max = self.max_first() as i64;
                self.first = (self.first as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Char(c) if self.page == OrderPage::Amount => {
                if let Some(d) = c.to_digit(10) {
                    let kept = if self.fresh { 0 } else { self.amount };
                    self.fresh = false;
                    self.set_amount(kept * 10 + u64::from(d));
                }
            }
            UiEvent::Key(Key::Backspace) if self.page == OrderPage::Amount => {
                self.amount = (self.amount / 10).max(1);
                self.fresh = self.amount == 1;
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.click(),
            _ => {}
        }
        vec![]
    }
}

#[cfg(test)]
mod tests;
