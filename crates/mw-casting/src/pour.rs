//! 浇一炉：铜水从浇口一层层往外流，先到先灌。

use crate::grid::{Cell, Cut, H, SPOUT, W};
use crate::layout::Layout;

/// 铜水停下的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// 能到的格都灌到了。
    Spread,
    /// 走得太远，半路凉住了。
    Cold,
    /// 锅里的料用完了。
    Empty,
}

/// 成色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alloy {
    /// 锡太少，偏软。
    Soft,
    /// 正合适。
    Fine,
    /// 锡太多，偏脆。
    Brittle,
}

/// 铜水流过的路。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    /// 按先后灌到的格与它离浇口的步数，供窗口播放。
    pub order: Vec<(Cell, u32)>,
    /// 停下的原因。
    pub stop: Stop,
}

/// 一炉的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pour {
    /// 铜水流过的路。
    pub flow: Flow,
    /// 每个铸模灌到了几格，与铸模表同序。
    pub filled: Vec<u32>,
    /// 每个铸模都灌满了。
    pub full: bool,
    /// 成色。
    pub alloy: Alloy,
}

impl Pour {
    /// 铸成了：全部灌满而且成色合适。没铸成就全部回炉，不扣料。
    pub fn done(&self) -> bool {
        self.full && self.alloy == Alloy::Fine
    }
}

/// 锡在一锅里占的千分比。
pub fn tin_permille(copper: u32, tin: u32) -> u32 {
    tin * 1000 / (copper + tin).max(1)
}

/// 铜水最远能流几格。锡越多熔点越低，凉得越慢。
pub fn reach(permille: u32) -> u32 {
    26 + permille * 3 / 100
}

/// 按挖好的槽和锡的份数浇一炉。
pub fn pour(layout: &Layout, cut: &Cut, tin: u32) -> Pour {
    let permille = tin_permille(layout.copper, tin);
    let far = reach(permille);
    let mut seen = [0u32; H as usize];
    seen[usize::from(SPOUT.1)] |= 1 << SPOUT.0;
    let mut order = vec![(SPOUT, 0)];
    let mut stop = Stop::Spread;
    let mut next = 0;
    'flow: while let Some(&((x, y), steps)) = order.get(next) {
        next += 1;
        let around = [
            (x.wrapping_add(1), y),
            (x, y.wrapping_add(1)),
            (x, y.wrapping_sub(1)),
            (x.wrapping_sub(1), y),
        ];
        for cell in around {
            if cell.0 >= W || cell.1 >= H || (seen[usize::from(cell.1)] >> cell.0) & 1 == 1 {
                continue;
            }
            if !cut.get(cell) && layout.mold_at(cell).is_none() {
                continue;
            }
            if steps == far {
                stop = Stop::Cold;
                continue;
            }
            if order.len() as u32 >= layout.pot {
                stop = Stop::Empty;
                break 'flow;
            }
            seen[usize::from(cell.1)] |= 1 << cell.0;
            order.push((cell, steps + 1));
        }
    }
    let mut filled = vec![0; layout.molds.len()];
    for (cell, _) in &order {
        if let Some(i) = layout.mold_at(*cell) {
            filled[i] += 1;
        }
    }
    let full = layout
        .molds
        .iter()
        .zip(&filled)
        .all(|(m, f)| m.size() == *f);
    let alloy = if permille < layout.good.0 {
        Alloy::Soft
    } else if permille > layout.good.1 {
        Alloy::Brittle
    } else {
        Alloy::Fine
    };
    Pour {
        flow: Flow { order, stop },
        filled,
        full,
        alloy,
    }
}
