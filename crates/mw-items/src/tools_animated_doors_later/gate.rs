//! 大门模块与控制器：拼成宽 2 至 8、高 2 至 6 的大门，整体作为一个结构。

use std::collections::BTreeSet;

/// 大门最小宽。
pub const GATE_W_MIN: u32 = 2;
/// 大门最大宽。
pub const GATE_W_MAX: u32 = 8;
/// 大门最小高。
pub const GATE_H_MIN: u32 = 2;
/// 大门最大高。
pub const GATE_H_MAX: u32 = 6;

/// 门框检测失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateError {
    /// 没有模块。
    Empty,
    /// 模块没有拼满一个矩形（有空洞或不规则）。
    NotRectangle,
    /// 宽超出 2 至 8。
    BadWidth(u32),
    /// 高超出 2 至 6。
    BadHeight(u32),
}

/// 一个整体大门结构，由大门控制器检测门框后统一开合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gate {
    /// 门框左下角（列，行）。
    pub origin: (i32, i32),
    /// 宽。
    pub width: u32,
    /// 高。
    pub height: u32,
    /// 是否开着，全体模块同步。
    pub open: bool,
}

impl Gate {
    /// 由模块所在格检测门框：必须恰好拼满一个矩形且尺寸合规，否则报错。
    pub fn detect(cells: &[(i32, i32)]) -> Result<Gate, GateError> {
        let set: BTreeSet<(i32, i32)> = cells.iter().copied().collect();
        if set.is_empty() {
            return Err(GateError::Empty);
        }
        let min_x = set.iter().map(|c| c.0).min().unwrap_or(0);
        let max_x = set.iter().map(|c| c.0).max().unwrap_or(0);
        let min_y = set.iter().map(|c| c.1).min().unwrap_or(0);
        let max_y = set.iter().map(|c| c.1).max().unwrap_or(0);
        let width = (max_x - min_x + 1) as u32;
        let height = (max_y - min_y + 1) as u32;
        if set.len() as u32 != width * height {
            return Err(GateError::NotRectangle);
        }
        if !(GATE_W_MIN..=GATE_W_MAX).contains(&width) {
            return Err(GateError::BadWidth(width));
        }
        if !(GATE_H_MIN..=GATE_H_MAX).contains(&height) {
            return Err(GateError::BadHeight(height));
        }
        Ok(Gate {
            origin: (min_x, min_y),
            width,
            height,
            open: false,
        })
    }

    /// 模块总数。
    pub fn segments(&self) -> u32 {
        self.width * self.height
    }

    /// 统一开合：整体一次切换。
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// 某格当前是否挡路：关着时框内每格都挡，开着全放行。
    pub fn blocks(&self, cell: (i32, i32)) -> bool {
        let inside = cell.0 >= self.origin.0
            && cell.0 < self.origin.0 + self.width as i32
            && cell.1 >= self.origin.1
            && cell.1 < self.origin.1 + self.height as i32;
        inside && !self.open
    }
}
