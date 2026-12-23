//! 下单窗口的输入事件与按钮点击处理。

use super::*;

impl OrderScreen {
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
                    self.sounds.push(UiSound::Click);
                }
                if confirm {
                    self.sounds.push(UiSound::Click);
                    return self.plan_action();
                }
                if self.keep_rect().contains(x, y) {
                    self.sounds.push(UiSound::Click);
                    return vec![UiAction::OrderKeep {
                        item: self.item,
                        qty: self.amount,
                    }];
                }
                if back {
                    self.sounds.push(UiSound::Back);
                    return vec![UiAction::Closed];
                }
            }
            OrderPage::Plan { ready, .. } => {
                if confirm {
                    if *ready {
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::OrderStart {
                            item: self.item,
                            qty: self.amount,
                        }];
                    }
                    self.sounds.push(UiSound::Denied);
                }
                if back {
                    self.sounds.push(UiSound::Back);
                    self.page = OrderPage::Amount;
                }
            }
            OrderPage::Jobs(lines) => {
                let row = (0..VISIBLE).find(|&r| self.cancel_rect(r).contains(x, y));
                if let Some(line) = row.and_then(|r| lines.get(self.first + r)) {
                    self.sounds.push(UiSound::Click);
                    return vec![UiAction::OrderCancel { id: line.id }];
                }
                if back {
                    self.sounds.push(UiSound::Back);
                    return vec![UiAction::Closed];
                }
            }
        }
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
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
