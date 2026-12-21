//! 调度节点页：列出节点上的模块，可删、可加，改完点“应用”。
//!
//! 界面不认识物流包。它拿到节点现有的设置行（`route:kits:` 与 `route:add:`），
//! 玩家在这里改模块和扩位件数，点“应用”时返回完整的新设置行（第一条是 `route:clear`），
//! 外壳逐条当设置发给节点。要选物品的模块用候选格里选中的那一种，数值用加减键调。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, grid_rects, grid_width, panel, slot};
use mw_items::{ItemId, ItemRegistry, ItemStack};

mod hand;

const COLS: usize = 9;
const ROW_H: f32 = 18.0;
const ADDS: [&str; 7] = [
    "receive", "supply", "maintain", "desk", "extract", "sweep", "terminus",
];
const STEPS: [i64; 4] = [-10, -1, 1, 10];

/// “应用”提交从清空开始的完整设置，手持物品按钮只提交一条命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteChoice {
    pub lines: Vec<String>,
}

pub struct RouteScreen {
    title: String,
    hand: Option<hand::Hand>,
    mods: Vec<String>,
    kits: u8,
    slots: usize,
    candidates: Vec<(ItemId, String)>,
    pick: Option<usize>,
    amount: u32,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl RouteScreen {
    /// `config` 是节点现有的设置行；`slots` 是不含扩位件的模块位数；`candidates` 是（物品，登记键）。
    pub fn new(
        size: (f32, f32),
        title: String,
        config: &[String],
        slots: usize,
        candidates: Vec<(ItemId, String)>,
    ) -> Self {
        let mut kits = 0;
        let mut mods = Vec::new();
        for line in config {
            if let Some(k) = line.strip_prefix("route:kits:") {
                kits = k.parse().unwrap_or(0);
            } else if let Some(m) = line.strip_prefix("route:add:") {
                mods.push(m.to_owned());
            }
        }
        let cand_rows = candidates.len().div_ceil(COLS).clamp(1, 3);
        let w = grid_width(COLS).max(360.0) + 2.0 * PAD;
        let h = 30.0
            + (slots + 2) as f32 * ROW_H
            + 30.0
            + cand_rows as f32 * (SLOT_SIZE + SLOT_GAP)
            + 62.0
            + 30.0
            + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        Self {
            title,
            hand: None,
            mods,
            kits,
            slots,
            candidates,
            pick: None,
            amount: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
        }
    }

    fn capacity(&self) -> usize {
        self.slots + usize::from(self.kits)
    }

    fn mod_row(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 28.0 + i as f32 * ROW_H,
            self.rect.w - 2.0 * PAD - 22.0,
            ROW_H - 2.0,
        )
    }

    fn del_btn(&self, i: usize) -> Rect {
        let r = self.mod_row(i);
        Rect::new(r.right() + 4.0, r.y, 18.0, r.h)
    }

    fn param_y(&self) -> f32 {
        self.rect.y + 34.0 + (self.slots + 2) as f32 * ROW_H
    }

    fn step_btns(&self) -> Vec<Rect> {
        let y = self.param_y();
        (0..4)
            .map(|i| Rect::new(self.rect.x + PAD + 150.0 + i as f32 * 44.0, y, 40.0, 20.0))
            .collect()
    }

    fn cand_cells(&self) -> Vec<Rect> {
        let mut cells = grid_rects(
            self.rect.x + PAD,
            self.param_y() + 26.0,
            COLS,
            self.candidates.len().div_ceil(COLS),
        );
        cells.truncate(self.candidates.len().min(COLS * 3));
        cells
    }

    fn add_btns(&self) -> Vec<Rect> {
        let rows = self.candidates.len().div_ceil(COLS).clamp(1, 3) as f32;
        let y = self.param_y() + 30.0 + rows * (SLOT_SIZE + SLOT_GAP);
        let w = (self.rect.w - 2.0 * PAD - 6.0 * 3.0) / 7.0;
        (0..7)
            .map(|i| Rect::new(self.rect.x + PAD + i as f32 * (w + 3.0), y, w, 22.0))
            .collect()
    }

    fn kit_btns(&self) -> (Rect, Rect) {
        let y = self.add_btns()[0].bottom() + 4.0;
        (
            Rect::new(self.rect.x + PAD + 90.0, y, 22.0, 20.0),
            Rect::new(self.rect.x + PAD + 150.0, y, 22.0, 20.0),
        )
    }

    fn bottom_btns(&self) -> (Rect, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let half = (self.rect.w - 3.0 * PAD) / 2.0;
        (
            Rect::new(self.rect.x + PAD, y, half, 26.0),
            Rect::new(self.rect.x + 2.0 * PAD + half, y, half, 26.0),
        )
    }

    fn key(&self) -> Option<&str> {
        self.pick.map(|i| self.candidates[i].1.as_str())
    }

    /// 要加的模块文本；缺物品的返回 `None`。
    fn new_module(&self, kind: &str) -> Option<String> {
        let n = self.amount;
        let any = self.key().unwrap_or("*");
        Some(match kind {
            "receive" => format!("receive:{any}:{n}"),
            "supply" => format!("supply:{any}:{n}"),
            "maintain" => format!("maintain:{}:{n}", self.key()?),
            "extract" => format!("extract:{}:{any}", n.min(2)),
            "terminus" => format!("terminus:{n}"),
            other => other.to_owned(),
        })
    }

    fn apply(&self) -> Vec<UiAction> {
        let mut lines = vec![
            "route:clear".to_owned(),
            format!("route:kits:{}", self.kits),
        ];
        lines.extend(self.mods.iter().map(|m| format!("route:add:{m}")));
        vec![
            UiAction::ApplyRoute(RouteChoice { lines }),
            UiAction::Closed,
        ]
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
        if let Some(cmd) = self.hand_click(x, y) {
            return cmd;
        }
        if let Some(i) = (0..self.mods.len()).find(|&i| self.del_btn(i).contains(x, y)) {
            self.mods.remove(i);
        } else if let Some(i) = self.step_btns().iter().position(|r| r.contains(x, y)) {
            self.amount = (i64::from(self.amount) + STEPS[i]).clamp(0, 9999) as u32;
        } else if let Some(i) = self.cand_cells().iter().position(|r| r.contains(x, y)) {
            self.pick = (self.pick != Some(i)).then_some(i);
        } else if let Some(i) = self.add_btns().iter().position(|r| r.contains(x, y)) {
            if self.mods.len() < self.capacity() {
                if let Some(m) = self.new_module(ADDS[i]) {
                    self.mods.push(m);
                }
            }
        } else if self.kit_btns().0.contains(x, y) {
            self.kits = self.kits.saturating_sub(1);
            self.mods.truncate(self.capacity());
        } else if self.kit_btns().1.contains(x, y) {
            self.kits = (self.kits + 1).min(2);
        } else if self.bottom_btns().0.contains(x, y) {
            return self.apply();
        } else if self.bottom_btns().1.contains(x, y) {
            return vec![UiAction::Closed];
        }
        vec![]
    }

    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        for i in 0..self.capacity() {
            let r = self.mod_row(i);
            out.fill(r, SLOT);
            out.frame(r, PANEL_EDGE, 1.0);
            if let Some(m) = self.mods.get(i) {
                out.text(r.x + 6.0, r.y + 3.0, m, TEXT_SIZE, TEXT, Align::Left);
                button(out, self.del_btn(i), "x", hover(self.del_btn(i)), true);
            }
        }
        let y = self.param_y();
        out.text(
            self.rect.x + PAD,
            y + 4.0,
            crate::i18n::tr_args("ui.route.amount", &[("n", &self.amount.to_string())]),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        for (r, step) in self.step_btns().into_iter().zip(STEPS) {
            button(out, r, &format!("{step:+}"), hover(r), true);
        }
        for (i, r) in self.cand_cells().into_iter().enumerate() {
            let stack = Some(ItemStack::new(self.candidates[i].0, 1));
            slot(out, reg, r, stack, hover(r), self.pick == Some(i));
        }
        for (r, kind) in self.add_btns().into_iter().zip(ADDS) {
            let label = crate::i18n::tr(&format!("ui.route.add.{kind}"));
            button(out, r, &label, hover(r), self.mods.len() < self.capacity());
        }
        let (minus, plus) = self.kit_btns();
        out.text(
            self.rect.x + PAD,
            minus.y + 4.0,
            crate::i18n::tr_args("ui.route.kits", &[("n", &self.kits.to_string())]),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        button(out, minus, "-", hover(minus), true);
        button(out, plus, "+", hover(plus), true);
        self.draw_hand(out);
        let (apply, cancel) = self.bottom_btns();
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

#[cfg(test)]
mod tests;
