//! 被信号停住的受控方块。漏斗一类的方块按自己的周期动作，要知道的是周期边界那一刻有没有信号，
//! 而不是宿主这次推进结束时有没有，否则结果会随帧长变化。

use crate::site::{Site, STEP_MS};
use mw_signal::Cell;
use std::collections::BTreeSet;

/// 最近一次推进里受控方块的变化，够往回推出中途任一步的状态。
#[derive(Clone, Debug, Default)]
pub(crate) struct Trace {
    /// 这次推进从第几步之后开始。
    pub from: u64,
    /// 第几步、哪一格、变化前的强度，按步升序。
    pub changes: Vec<(u64, Cell, u8)>,
}

impl Site {
    /// 最近一次推进越过的每个 `period_ms` 整数倍时刻，以及那时收到信号的受控方块，按时刻升序。
    /// `period_ms` 要是 [`STEP_MS`] 的整数倍。
    pub fn held_every(&self, period_ms: u64) -> Vec<(u64, BTreeSet<Cell>)> {
        let every = (period_ms / STEP_MS).max(1);
        let done = self.done.unwrap_or(0);
        let slots = self.trace.from / every + 1..=done / every;
        if slots.is_empty() {
            return Vec::new();
        }
        let on = |c: &Cell| self.circuit.level(*c) > 0;
        let mut held: BTreeSet<Cell> = self.receivers.iter().copied().filter(on).collect();
        let mut later = self.trace.changes.iter().rev().peekable();
        let mut out = Vec::new();
        for slot in slots.rev() {
            // 从现在往回撤销这个时刻之后的变化。
            while let Some((_, cell, old)) = later.next_if(|c| c.0 > slot * every) {
                if *old > 0 {
                    held.insert(*cell);
                } else {
                    held.remove(cell);
                }
            }
            out.push((slot * every * STEP_MS, held.clone()));
        }
        out.reverse();
        out
    }
}

impl Site {
    /// 最近一次推进里受控方块从没信号变成有信号的时刻（游戏毫秒），按时刻升序。
    pub fn rises(&self) -> Vec<(u64, Cell)> {
        let changes = self.trace.changes.iter();
        changes
            .filter(|c| c.2 == 0)
            .map(|c| (c.0 * STEP_MS, c.1))
            .collect()
    }
}
