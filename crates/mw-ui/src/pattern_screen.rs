//! 工艺卡编码终端：上面挑物品，下面摆输入和产物，写成一张工艺卡。
//!
//! 界面不认识配方和库网。摆放变了交出 [`UiAction::PatternEdit`]，外壳算好合成成品后用
//! [`PatternScreen::set_status`] 换上；点“写入”交出 [`UiAction::PatternWrite`]。
//! 点物品拿在鼠标上，左键放进格子，右键清格；加工模式下在格子上滚轮改数量（Shift 一次 10）。

pub(crate) mod draw;
mod events;

use mw_items::lookup::search;
use mw_items::{ItemId, ItemRegistry, Recipe};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 一个格子：物品编号与数量。
pub type PatternCell = Option<(u32, u32)>;

/// 终端里摆好的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternCells {
    pub processing: bool,
    pub inputs: [PatternCell; 9],
    /// 仅加工模式使用，第一项是主产物。
    pub outputs: [PatternCell; 3],
}

/// 外壳给的状态：合成成品、空白卡数量、上次写卡的提示。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternStatus {
    pub result: Option<(u32, u32)>,
    pub blanks: u64,
    pub message: String,
}

pub(crate) const COLS: usize = 9;
pub(crate) const PICK_ROWS: usize = 4;
const CELL: f32 = SLOT_SIZE;
const PITCH: f32 = CELL + 2.0;
const MAX_COUNT: u32 = 999;

pub struct PatternScreen {
    cells: PatternCells,
    status: PatternStatus,
    search: String,
    found: Vec<ItemId>,
    first: usize,
    ghost: Option<u32>,
    shift: bool,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl PatternScreen {
    pub fn new(size: (f32, f32), items: &ItemRegistry, status: PatternStatus) -> Self {
        let w = 2.0 * PAD + COLS as f32 * PITCH - 2.0;
        let h = 58.0 + PICK_ROWS as f32 * PITCH + 10.0 + 3.0 * PITCH + 36.0 + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        Self {
            cells: PatternCells::default(),
            status,
            search: String::new(),
            found: search(items, ""),
            first: 0,
            ghost: None,
            shift: false,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 当前摆放是否满足写卡条件。
    pub(crate) fn is_ready(&self) -> bool {
        if self.cells.processing {
            self.cells.inputs.iter().any(Option::is_some) && self.cells.outputs[0].is_some()
        } else {
            self.status.result.is_some()
        }
    }

    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    pub fn cells(&self) -> &PatternCells {
        &self.cells
    }

    pub fn status(&self) -> &PatternStatus {
        &self.status
    }

    pub fn set_status(&mut self, status: PatternStatus) {
        self.status = status;
    }

    /// 按一条查到的配方填好：手工与工作台配方进合成模式，设备配方进加工模式。
    pub fn fill_recipe(&mut self, recipe: &Recipe) -> Vec<UiAction> {
        let mut cells = PatternCells {
            processing: recipe.station != "hand" && recipe.station != "workbench",
            ..PatternCells::default()
        };
        match &recipe.kind {
            mw_items::Kind::Shaped { w, cells: c, .. } => {
                for (i, item) in c.iter().enumerate() {
                    let at = i / w * 3 + i % w;
                    if let (Some(item), true) = (item, at < 9) {
                        cells.inputs[at] = Some((item.0, 1));
                    }
                }
            }
            mw_items::Kind::Shapeless(list) => {
                for (slot, item) in cells.inputs.iter_mut().zip(list) {
                    *slot = Some((item.0, 1));
                }
            }
            mw_items::Kind::Process { .. } => {
                for (slot, s) in cells.inputs.iter_mut().zip(recipe.ingredients()) {
                    *slot = Some((s.item.0, s.count));
                }
            }
        }
        if cells.processing {
            cells.outputs[0] = Some((recipe.output.item.0, recipe.output.count));
        }
        self.cells = cells;
        self.changed()
    }

    fn changed(&mut self) -> Vec<UiAction> {
        self.status.result = None;
        self.status.message.clear();
        vec![UiAction::PatternEdit(Box::new(self.cells.clone()))]
    }

    fn max_first(&self) -> usize {
        self.found.len().div_ceil(COLS).saturating_sub(PICK_ROWS)
    }

    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + 100.0,
            self.rect.y + 30.0,
            self.rect.w - 100.0 - PAD,
            22.0,
        )
    }

    pub fn mode_rect(&self) -> Rect {
        Rect::new(self.rect.x + PAD, self.rect.y + 30.0, 82.0, 22.0)
    }

    pub fn pick_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    fn area_y(&self) -> f32 {
        self.rect.y + 58.0 + PICK_ROWS as f32 * PITCH + 10.0
    }

    pub fn input_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 16.0 + (i % 3) as f32 * PITCH,
            self.area_y() + (i / 3) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub fn output_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 16.0 + 3.0 * PITCH + 60.0,
            self.area_y() + i as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub fn write_rect(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 110.0,
            self.area_y() + PITCH,
            110.0,
            26.0,
        )
    }

    pub fn clear_rect(&self) -> Rect {
        let w = self.write_rect();
        Rect::new(w.x, w.bottom() + 8.0, w.w, w.h)
    }

    fn hit(&self, n: usize, rect: impl Fn(usize) -> Rect) -> Option<usize> {
        let (x, y) = self.pointer;
        (0..n).find(|&i| rect(i).contains(x, y))
    }

    /// 鼠标下的格子：输入在前，加工模式的产物在后。
    fn cell_at(&mut self) -> Option<&mut PatternCell> {
        if let Some(i) = self.hit(9, |i| self.input_rect(i)) {
            return Some(&mut self.cells.inputs[i]);
        }
        if !self.cells.processing {
            return None;
        }
        let i = self.hit(3, |i| self.output_rect(i))?;
        Some(&mut self.cells.outputs[i])
    }
}

#[cfg(test)]
mod tests;
