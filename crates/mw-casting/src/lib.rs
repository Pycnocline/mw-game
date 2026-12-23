//! 砂床浇铸的规则：在砂床上挖槽，把一锅铜锡水引到各个铸模里。
//!
//! 只管格子、流动、成色和手艺记录，不认识方块、背包、窗口和时间。物品只以标识出现，
//! 由宿主核对存货、扣料和发货。同样的砂床和配料总得到同样的结果，没有随机。
//!
//! 没铸成时一份料也不扣：没灌满和成色不对的铸件都回炉。

mod grid;
mod layout;
mod pour;
mod save;
mod wire;

pub use grid::{Cell, Cut, H, SPOUT, W};
pub use layout::{Layout, Mold, COPPER, LAYOUTS, MAX_TIN, TIN};
pub use pour::{pour, reach, tin_permille, Alloy, Flow, Pour, Stop};
pub use save::{Beds, DOMAIN};
pub use wire::{bed_text, parse_bed, read_window, window, WINDOW};

/// 一张砂床：选了哪套铸模、放几份锡、挖了哪些槽。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bed {
    layout: usize,
    /// 每炉放几份锡。
    pub tin: u32,
    cut: Cut,
}

impl Default for Bed {
    fn default() -> Self {
        Self {
            layout: 0,
            tin: 1,
            cut: Cut::default(),
        }
    }
}

impl Bed {
    /// 当前这套铸模。
    pub fn layout(&self) -> &'static Layout {
        &LAYOUTS[self.layout]
    }

    /// 当前这套铸模在 [`LAYOUTS`] 里的位置。
    pub fn layout_index(&self) -> usize {
        self.layout
    }

    /// 挖好的槽。
    pub fn cut(&self) -> &Cut {
        &self.cut
    }

    /// 换一套铸模，砂床随之抹平。没有这一套时不动并返回假。
    pub fn select(&mut self, layout: usize) -> bool {
        if layout >= LAYOUTS.len() {
            return false;
        }
        if layout != self.layout {
            self.layout = layout;
            self.cut = Cut::default();
        }
        true
    }

    /// 挖开或填回一格，返回是否有变化。浇口、铸模和界外不能动。
    pub fn dig(&mut self, cell: Cell, open: bool) -> bool {
        if cell == SPOUT || self.layout().mold_at(cell).is_some() {
            return false;
        }
        self.cut.set(cell, open)
    }

    /// 抹平砂床。
    pub fn smooth(&mut self) {
        self.cut = Cut::default();
    }

    /// 按现在的槽和配料浇一炉，不改砂床。
    pub fn pour(&self) -> Pour {
        pour(self.layout(), &self.cut, self.tin)
    }
}
