//! 自己会变的开关：压力板跟着身体，按钮到时弹起。

use crate::piece::{Piece, Switch};
use crate::site::Site;
use mw_signal::Cell;
use std::collections::BTreeSet;

impl Site {
    /// 换成这一刻踩着的压力板。
    pub(crate) fn stand(&mut self, feet: &[Cell]) {
        if feet.is_empty() && self.stood.is_empty() {
            return;
        }
        let plate = |c: &Cell| {
            let piece = self.shown.get(c).map(|s| s.piece);
            matches!(piece, Some(Piece::Switch(Switch::Plate, _)))
        };
        let stood: BTreeSet<Cell> = feet.iter().copied().filter(plate).collect();
        let old = std::mem::replace(&mut self.stood, stood);
        let moved: Vec<Cell> = old.symmetric_difference(&self.stood).copied().collect();
        for cell in moved {
            self.refresh_source(cell, false);
            // 还没载入的压力板也要松开。
            if !self.stood.contains(&cell) {
                self.circuit.set_source(cell, 0);
            }
            self.enqueue(cell);
        }
    }

    /// 弹起到时的按钮。
    pub(crate) fn release(&mut self, step: u64) {
        let due: Vec<Cell> = self
            .buttons
            .iter()
            .filter(|(_, &until)| until <= step)
            .map(|(&c, _)| c)
            .collect();
        for cell in due {
            self.buttons.remove(&cell);
            self.circuit.set_source(cell, 0);
            self.enqueue(cell);
        }
    }
}
