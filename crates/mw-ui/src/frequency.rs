//! 同频箱和随身袋共用的只读窗口。每次点击只发一条意图，内容以宿主回传为准。
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::{item_def_name, tr, tr_args};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel, slot, tooltip};
use crate::{Ui, UiAction};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

const STEPS: [i32; 6] = [-100, -10, -1, 1, 10, 100];

/// 窗口快照，只有已开袋或已配对的实体箱才有库存。
pub struct FrequencyView {
    /// 目标格或宿主指定的手持目标。
    pub pos: [i32; 3],
    /// 已提交的频码，0 表示未设。
    pub code: u16,
    /// 袋的剩余电荷，实体箱为 None。
    pub charge: Option<u8>,
    /// 是否已有配对箱。
    pub paired: bool,
    /// 已获准查看与存取的物品。
    pub stock: Option<Vec<ItemStack>>,
}

/// 频码增减、开袋和共享库存页。
pub struct FrequencyScreen {
    view: FrequencyView,
    edit: u16,
    pointer: (f32, f32),
    panel: Rect,
    size: (f32, f32),
    page: usize,
    waiting: bool,
}

impl Ui {
    /// 刷新保留尚未提交的频码编辑和背包页码。
    pub fn show_frequency(&mut self, view: FrequencyView) {
        if let crate::Screen::Frequency(s) = &mut self.screen {
            if s.view.pos == view.pos {
                if s.view.code != view.code {
                    s.edit = view.code.max(1);
                }
                s.view = view;
                s.waiting = false;
                return;
            }
        }
        let (w, h) = (372., 343.);
        let panel = Rect::new(
            ((self.size.0 - w) * 0.5).max(0.),
            ((self.size.1 - h) * 0.5).max(0.),
            w,
            h,
        );
        self.screen = crate::Screen::Frequency(Box::new(FrequencyScreen {
            edit: view.code.max(1),
            view,
            pointer: (0., 0.),
            panel,
            size: self.size,
            page: 0,
            waiting: false,
        }));
    }
}

impl FrequencyScreen {
    /// 用于匹配服务端返回的窗口更新。
    pub fn target(&self) -> [i32; 3] {
        self.view.pos
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(self.panel.x + x, self.panel.y + y, w, h)
    }
    fn step(&self, i: usize) -> Rect {
        self.rect(10. + 43. * i as f32, 30., 40., 23.)
    }
    fn apply(&self) -> Rect {
        self.rect(271., 30., 91., 23.)
    }
    fn close(&self) -> Rect {
        self.rect(337., 5., 25., 20.)
    }
    fn cell(&self, i: usize) -> Rect {
        let k = SLOT_SIZE + SLOT_GAP;
        let extra = if i >= 18 { 23. } else { 0. };
        self.rect(
            12. + k * (i % 9) as f32,
            82. + extra + k * (i / 9) as f32,
            SLOT_SIZE,
            SLOT_SIZE,
        )
    }
    fn hover(&self, r: Rect) -> bool {
        r.contains(self.pointer.0, self.pointer.1)
    }

    fn opened(&self) -> bool {
        self.view.stock.is_some() && self.edit == self.view.code
    }

    fn verb(&self) -> Option<&'static str> {
        if self.edit != self.view.code {
            Some(if self.view.charge.is_some() {
                "tune"
            } else {
                "pair"
            })
        } else if self.view.charge.is_some_and(|v| v > 0) && self.view.paired && !self.opened() {
            Some("open")
        } else {
            None
        }
    }

    fn send(&mut self, spec: String) -> Vec<UiAction> {
        self.waiting = true;
        vec![UiAction::Frequency {
            pos: self.view.pos,
            spec,
        }]
    }

    fn exit(&mut self) -> Vec<UiAction> {
        let mut actions = if self.view.charge.is_some()
            && (self.view.stock.is_some() || (self.waiting && self.verb() == Some("open")))
        {
            self.send(format!("freq:close:{}", self.view.code))
        } else {
            Vec::new()
        };
        actions.push(UiAction::Closed);
        actions
    }

    fn stack(&self, i: usize, p: &PlayerInv) -> Option<ItemStack> {
        if i < 18 {
            self.view.stock.as_ref()?.get(i).copied()
        } else {
            p.inv.get(self.page * 36 + i - 18)
        }
    }

    pub(crate) fn event(
        &mut self,
        event: &UiEvent,
        reg: &ItemRegistry,
        p: &PlayerInv,
    ) -> Vec<UiAction> {
        let (activate, one) = match *event {
            UiEvent::Key(Key::Escape | Key::Inventory) => return self.exit(),
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                return vec![];
            }
            UiEvent::Scroll(d) if p.inv.len() > 36 => {
                self.page = (self.page as i32 + d.signum())
                    .clamp(0, (p.inv.len().div_ceil(36) - 1) as i32)
                    as usize;
                return vec![];
            }
            UiEvent::Key(Key::Enter) => (true, false),
            UiEvent::Press {
                button: Button::Left,
                ..
            } if self.hover(self.close()) => return self.exit(),
            UiEvent::Press { button, .. } => (self.hover(self.apply()), button == Button::Right),
            _ => return vec![],
        };
        if self.waiting {
            return vec![];
        }
        if activate {
            if let Some(verb) = self.verb() {
                return self.send(format!("freq:{verb}:{}", self.edit));
            }
        } else if let Some(i) = (0..6).find(|&i| self.hover(self.step(i))) {
            self.edit = (i32::from(self.edit) + STEPS[i]).clamp(1, 999) as u16;
        } else if self.opened() {
            if let Some(i) = (0..54).find(|&i| self.hover(self.cell(i))) {
                if let Some(stack) = self.stack(i, p).filter(|s| s.data.is_none()) {
                    let n = if one { 1 } else { stack.count };
                    let verb = if i < 18 { "take" } else { "put" };
                    let key = &reg.get(stack.item).key;
                    return self.send(format!("freq:{verb}:{}:{key}:{n}", self.edit));
                }
            }
        }
        vec![]
    }

    pub(crate) fn draw(&self, reg: &ItemRegistry, p: &PlayerInv, out: &mut DrawList) {
        out.fill(Rect::new(0., 0., self.size.0, self.size.1), SCRIM);
        let title = match self.view.charge {
            Some(n) => tr_args("ui.freq.pouch", &[("charge", &n.to_string())]),
            None => tr("ui.freq.chest"),
        };
        let frame = if self.opened() {
            self.panel
        } else {
            self.rect(0., 0., 372., 88.)
        };
        panel(out, frame, &format!("{title}   {:03}", self.edit));
        button(out, self.close(), "×", self.hover(self.close()), true);
        for (i, d) in STEPS.iter().enumerate() {
            button(
                out,
                self.step(i),
                &format!("{d:+}"),
                self.hover(self.step(i)),
                !self.waiting,
            );
        }
        let label = if self.verb() == Some("open") {
            tr("ui.freq.open")
        } else {
            tr("ui.label.apply")
        };
        button(
            out,
            self.apply(),
            &label,
            self.hover(self.apply()),
            self.verb().is_some() && !self.waiting,
        );
        let hint = if self.waiting {
            "ui.freq.wait"
        } else if self.edit != self.view.code {
            "ui.freq.choose"
        } else if self.opened() {
            "ui.freq.help"
        } else if self.view.charge == Some(0) {
            "ui.freq.empty"
        } else if self.view.paired {
            "ui.freq.cost"
        } else {
            "ui.freq.missing"
        };
        let (x, y) = (self.panel.x + 12., self.panel.y);
        out.text(x, y + 61., tr(hint), TEXT_SIZE, TEXT, Align::Left);
        if !self.opened() {
            return;
        }
        let mut bag = tr("ui.freq.bag");
        if p.inv.len() > 36 {
            bag.push_str(&format!(
                "   {}/{}",
                self.page + 1,
                p.inv.len().div_ceil(36)
            ));
        }
        out.text(x, y + 164., bag, TEXT_SIZE, TEXT_DIM, Align::Left);
        let mut tip = None;
        for i in 0..54 {
            let stack = self.stack(i, p);
            let r = self.cell(i);
            slot(out, reg, r, stack, self.hover(r), false);
            if self.hover(r) {
                tip = stack.map(|s| {
                    if s.data.is_some() {
                        tr("ui.freq.data")
                    } else {
                        item_def_name(reg.get(s.item))
                    }
                });
            }
        }
        if let Some(text) = tip {
            tooltip(out, &text, self.pointer.0, self.pointer.1, self.size);
        }
    }
}

#[cfg(test)]
mod tests;
