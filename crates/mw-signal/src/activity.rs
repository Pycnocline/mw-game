//! 给宿主的活动记录：哪些件的强度变过、是不是一直在快速翻转。外观按它更新，不必逐件扫描。

use crate::{Cell, Circuit};

/// 两次取记录之间变过这么多次，就算在快速翻转。
const BUSY_FLIPS: u8 = 2;

/// 一个件从上次取走记录以来的变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    /// 元件、信号源或受控端所在格。
    pub cell: Cell,
    /// 是否在快速翻转。为假时外观跟随当前强度即可。
    pub busy: bool,
}

impl Circuit {
    /// 有没有还没取走的活动，包括等着报告“不再快速翻转”的件。
    pub fn has_activity(&self) -> bool {
        !self.flipped.is_empty() || !self.busy.is_empty()
    }

    /// 取走活动记录。一直在快速翻转的件只在开始和停下时各报一次，所以满负荷的电路也只产生很短的清单。
    /// 顺序由摆放经过决定，拆掉的件可能还在里面，由调用方核对。
    pub fn take_activity(&mut self) -> Vec<Activity> {
        let mut out = Vec::new();
        let mut report = |cell, busy| out.push(Activity { cell, busy });
        for r in std::mem::take(&mut self.busy) {
            let (cell, flips, busy) = self.activity_at(r);
            if *flips == 0 && std::mem::replace(busy, false) {
                report(cell, false);
            }
        }
        for r in std::mem::take(&mut self.flipped) {
            let (cell, flips, busy) = self.activity_at(r);
            let now = std::mem::take(flips) >= BUSY_FLIPS;
            let was = std::mem::replace(busy, now);
            if !(now && was) {
                report(cell, now);
            }
            if now {
                self.busy.push(r);
            }
        }
        out
    }

    fn activity_at(&mut self, r: u32) -> (Cell, &mut u8, &mut bool) {
        let i = (r >> 1) as usize;
        if r & 1 == 1 {
            let t = &mut self.sinks;
            (t.cell[i], &mut t.flips[i], &mut t.busy[i])
        } else {
            let t = &mut self.drivers;
            (t.cell[i], &mut t.flips[i], &mut t.busy[i])
        }
    }

    /// 没有任何在途或待算的变化：再推进多少步结果都一样，宿主可以跳过这些步。
    pub fn is_idle(&self) -> bool {
        !self.sweeping
            && self.edits.is_empty()
            && self.dirty.is_empty()
            && self.dirty_sinks.is_empty()
            && self.touched.is_empty()
            && self.wheel.iter().all(Vec::is_empty)
    }

    /// 从 `min` 起边长为 `side` 的立方体里已生效的件的坐标，升序。
    pub fn cells_in(&self, min: Cell, side: i32) -> Vec<Cell> {
        self.cells.within(min, side)
    }
}
