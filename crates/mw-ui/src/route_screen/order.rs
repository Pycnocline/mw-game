//! 请求器页每次只提交一条绑定或下单命令，不提交模块编辑。

use super::*;
use crate::i18n::tr;

// Configure 文本最多 64 字节，留出 remote:order: 和 :9999。
const KEY_MAX: usize = 46;

pub(super) struct Order {
    pub(super) bound: bool,
    typed: String,
}

impl RouteScreen {
    /// 在已绑定的台上选择物品下单。在另一台上只提供重新绑定。
    pub fn show_order(&mut self, bound: bool) {
        self.order = Some(Order {
            bound,
            typed: String::new(),
        });
        self.amount = 1;
        self.pick = None;
        // 绑定页不需要候选格和数量；下单页也不需要模块按钮。
        self.rect.h = if bound {
            self.param_y() - self.rect.y
                + 30.0
                + self.candidates.len().div_ceil(COLS).clamp(1, 3) as f32 * (SLOT_SIZE + SLOT_GAP)
                + 34.0
                + PAD
        } else {
            118.0 + PAD
        };
        self.rect.y = ((self.size.1 - self.rect.h) * 0.5).floor().max(0.0);
    }

    /// 只有下单页接收物品登记键的键盘输入。
    pub fn typing(&self) -> bool {
        self.order.as_ref().is_some_and(|o| o.bound)
    }

    fn send_order(&mut self) -> Vec<UiAction> {
        let Some(order) = &self.order else {
            return vec![];
        };
        let command = if !order.bound {
            "remote:bind".to_owned()
        } else if order.typed.is_empty() || order.typed.len() > KEY_MAX {
            self.sounds.push(UiSound::Denied);
            return vec![];
        } else {
            format!("remote:order:{}:{}", order.typed, self.amount)
        };
        self.sounds.push(UiSound::Click);
        vec![
            UiAction::ApplyRoute(RouteChoice {
                lines: vec![command],
            }),
            UiAction::Closed,
        ]
    }

    pub(super) fn order_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let bound = self.typing();
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) if bound => return self.send_order(),
            UiEvent::Key(Key::Backspace) if bound => {
                self.pick = None;
                self.order.as_mut().unwrap().typed.pop();
            }
            UiEvent::Char(c) if bound && (c.is_ascii_alphanumeric() || c == '_') => {
                let key = &mut self.order.as_mut().unwrap().typed;
                if self.pick.take().is_some() {
                    key.clear();
                }
                if key.len() < KEY_MAX {
                    key.push(c.to_ascii_lowercase());
                }
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if self.bottom_btns().1.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return vec![UiAction::Closed];
                }
                if self.bottom_btns().0.contains(x, y) {
                    return self.send_order();
                }
                if !bound {
                    return vec![];
                }
                if let Some(i) = self.step_btns().iter().position(|r| r.contains(x, y)) {
                    let next = (i64::from(self.amount) + STEPS[i]).clamp(1, 9999) as u32;
                    self.sounds.push(if next == self.amount {
                        UiSound::Denied
                    } else {
                        UiSound::Click
                    });
                    self.amount = next;
                } else if let Some(i) = self.cand_cells().iter().position(|r| r.contains(x, y)) {
                    self.pick = Some(i);
                    self.order
                        .as_mut()
                        .unwrap()
                        .typed
                        .clone_from(&self.candidates[i].1);
                    self.sounds.push(UiSound::Click);
                }
            }
            _ => {}
        }
        vec![]
    }

    pub(super) fn draw_order(&self, out: &mut DrawList, order: &Order) {
        let (apply, cancel) = self.bottom_btns();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let (hint, action) = if order.bound {
            ("ui.route.order.hint", "ui.route.order.send")
        } else {
            ("ui.route.order.confirm", "ui.route.order.bind")
        };
        let x = self.rect.x + PAD;
        let y = self.rect.y + 34.0;
        out.text(x, y, tr(hint), TEXT_SIZE, TEXT, Align::Left);
        out.text(
            x,
            y + ROW_H,
            tr("ui.route.order.zone"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        if order.bound {
            let r = Rect::new(x, y + ROW_H * 2.0, self.rect.w - 2.0 * PAD, ROW_H + 2.0);
            crate::widgets::text_field(out, r, &order.typed, "", true, false);
        }
        button(
            out,
            apply,
            &tr(action),
            hover(apply),
            !order.bound || (1..=KEY_MAX).contains(&order.typed.len()),
        );
        button(out, cancel, &tr("ui.label.cancel"), hover(cancel), true);
    }
}
