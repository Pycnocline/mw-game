//! 设置表单页：面件与直插方块用。若干行“下拉、数值、名单”字段，底下应用、取下、取消。
//!
//! 界面不认识物流包：外壳摆好字段，玩家点“应用”时收回各字段的值自己翻译。
//! 下拉点一下换下一项；数值用四个按钮加减；名单点候选加进、点名单里的取消。

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{grid_rects, grid_width};
use mw_items::ItemId;

mod draw;

/// 一个字段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormField {
    /// 从几个选项里选一个。
    Choice {
        label: String,
        options: Vec<String>,
        at: usize,
    },
    /// `min..=max` 里的数。
    Number {
        label: String,
        value: u32,
        min: u32,
        max: u32,
    },
    /// 至多 `cap` 种物品。
    Items {
        label: String,
        items: Vec<ItemId>,
        cap: usize,
    },
}

/// 一个字段的值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormValue {
    Choice(usize),
    Number(u32),
    Items(Vec<ItemId>),
}

/// 玩家点了“应用”或“取下”。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormChoice {
    /// 点的是“取下”。
    pub remove: bool,
    /// 按字段顺序的值。
    pub values: Vec<FormValue>,
}

/// 名单一行最多放这么多项。
const COLS: usize = 9;
const LABEL_W: f32 = 88.0;
const ROW_H: f32 = SLOT_SIZE + SLOT_GAP + 4.0;
const STEPS: [(i64, &str); 4] = [(-10, "-10"), (-1, "-1"), (1, "+1"), (10, "+10")];
const STEP_W: f32 = 34.0;
const VALUE_W: f32 = 48.0;

pub struct FormScreen {
    title: String,
    fields: Vec<FormField>,
    candidates: Vec<ItemId>,
    /// 点候选时加进哪个名单字段。
    selected: usize,
    removable: bool,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl FormScreen {
    /// `removable` 为真时多一个“取下”按钮；`candidates` 是名单字段的可选物品。
    pub fn new(
        size: (f32, f32),
        title: String,
        fields: Vec<FormField>,
        candidates: Vec<ItemId>,
        removable: bool,
    ) -> Self {
        let selected = fields
            .iter()
            .position(|f| matches!(f, FormField::Items { .. }))
            .unwrap_or(0);
        let mut screen = Self {
            title,
            fields,
            candidates,
            selected,
            removable,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        let w = grid_width(COLS) + LABEL_W + 2.0 * PAD;
        let mut h = 28.0 + screen.fields.len() as f32 * ROW_H + 8.0 + 30.0 + PAD;
        if screen.has_items() {
            let rows = screen.candidates.len().div_ceil(COLS).clamp(1, 4);
            h += 22.0 + rows as f32 * (SLOT_SIZE + SLOT_GAP);
        }
        screen.rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        screen
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    fn has_items(&self) -> bool {
        self.fields
            .iter()
            .any(|f| matches!(f, FormField::Items { .. }))
    }

    fn row_y(&self, row: usize) -> f32 {
        self.rect.y + 28.0 + row as f32 * ROW_H
    }

    fn label_rect(&self, row: usize) -> Rect {
        Rect::new(self.rect.x + PAD, self.row_y(row), LABEL_W - 4.0, SLOT_SIZE)
    }

    fn value_x(&self) -> f32 {
        self.rect.x + PAD + LABEL_W
    }

    fn choice_rect(&self, row: usize) -> Rect {
        Rect::new(self.value_x(), self.row_y(row), 160.0, SLOT_SIZE)
    }

    /// 数值行的四个按钮，中间两个按钮之间留给数字。
    fn step_rects(&self, row: usize) -> [Rect; 4] {
        std::array::from_fn(|i| {
            let gap = if i >= 2 { VALUE_W } else { 0.0 };
            let x = self.value_x() + i as f32 * (STEP_W + 2.0) + gap;
            Rect::new(x, self.row_y(row), STEP_W, SLOT_SIZE)
        })
    }

    fn chips(&self, row: usize, n: usize) -> Vec<Rect> {
        let step = SLOT_SIZE + SLOT_GAP;
        (0..n)
            .map(|i| {
                Rect::new(
                    self.value_x() + i as f32 * step,
                    self.row_y(row),
                    SLOT_SIZE,
                    SLOT_SIZE,
                )
            })
            .collect()
    }

    fn candidate_cells(&self) -> Vec<Rect> {
        if !self.has_items() {
            return Vec::new();
        }
        let y = self.row_y(self.fields.len()) + 22.0;
        let mut cells = grid_rects(
            self.rect.x + PAD,
            y,
            COLS,
            self.candidates.len().div_ceil(COLS).min(4),
        );
        cells.truncate(self.candidates.len());
        cells
    }

    /// 应用、取下（可选）、取消。
    fn buttons(&self) -> (Rect, Option<Rect>, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let n = if self.removable { 3.0 } else { 2.0 };
        let w = (self.rect.w - (n + 1.0) * PAD) / n;
        let at = |i: f32| Rect::new(self.rect.x + PAD + i * (w + PAD), y, w, 26.0);
        (at(0.0), self.removable.then(|| at(1.0)), at(n - 1.0))
    }

    fn submit(&mut self, remove: bool) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        let values = self
            .fields
            .iter()
            .map(|f| match f {
                FormField::Choice { at, .. } => FormValue::Choice(*at),
                FormField::Number { value, .. } => FormValue::Number(*value),
                FormField::Items { items, .. } => FormValue::Items(items.clone()),
            })
            .collect();
        let choice = FormChoice { remove, values };
        vec![UiAction::ApplyForm(choice), UiAction::Closed]
    }

    /// 表单当前的各字段。
    pub fn fields(&self) -> &[FormField] {
        &self.fields
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) => return self.submit(false),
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
        for row in 0..self.fields.len() {
            let on_label = self.label_rect(row).contains(x, y);
            let choice = self.choice_rect(row).contains(x, y);
            let steps = self.step_rects(row);
            let chips = match &self.fields[row] {
                FormField::Items { items, .. } => self.chips(row, items.len()),
                _ => Vec::new(),
            };
            match &mut self.fields[row] {
                FormField::Choice { options, at, .. } if choice && !options.is_empty() => {
                    *at = (*at + 1) % options.len();
                    self.sounds.push(UiSound::Click);
                }
                FormField::Number {
                    value, min, max, ..
                } => {
                    if let Some(i) = steps.iter().position(|r| r.contains(x, y)) {
                        let next = (i64::from(*value) + STEPS[i].0)
                            .clamp(i64::from(*min), i64::from(*max))
                            as u32;
                        self.sounds.push(if next == *value {
                            UiSound::Denied
                        } else {
                            UiSound::Click
                        });
                        *value = next;
                    }
                }
                FormField::Items { items, .. } => {
                    if let Some(i) = chips.iter().position(|r| r.contains(x, y)) {
                        items.remove(i);
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    } else if on_label {
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    }
                }
                FormField::Choice { .. } => {}
            }
        }
        if let Some(i) = self.candidate_cells().iter().position(|r| r.contains(x, y)) {
            let item = self.candidates[i];
            if let Some(FormField::Items { items, cap, .. }) = self.fields.get_mut(self.selected) {
                if !items.contains(&item) && items.len() < *cap {
                    items.push(item);
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
            }
        }
        let (apply, remove, cancel) = self.buttons();
        if apply.contains(x, y) {
            return self.submit(false);
        }
        if remove.is_some_and(|r| r.contains(x, y)) {
            return self.submit(true);
        }
        if cancel.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return vec![UiAction::Closed];
        }
        vec![]
    }
}
