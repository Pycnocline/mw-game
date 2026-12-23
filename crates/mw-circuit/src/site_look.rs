//! 外观：每格该是什么样子，以及怎样限量换过去。

use crate::piece::{Look, Piece, Switch};
use crate::site::{lower_half, Site, LOOK_BUDGET};
use crate::tone::Tone;
use mw_signal::Cell;
use std::collections::BTreeMap;

impl Site {
    /// 这一格现在该是什么样子。
    pub(crate) fn wanted(&self, cell: Cell) -> Option<Piece> {
        let shown = self.shown.get(&cell)?;
        let look = || match (shown.busy, self.circuit.level(cell)) {
            (true, _) => Look::Busy,
            (_, 0) => Look::Off,
            _ => Look::On,
        };
        Some(match shown.piece {
            Piece::Switch(Switch::Button, _) => {
                Piece::Switch(Switch::Button, self.buttons.contains_key(&cell))
            }
            Piece::Switch(Switch::Plate, _) => {
                Piece::Switch(Switch::Plate, self.stood.contains(&cell))
            }
            Piece::Lamp(_) => Piece::Lamp(look()),
            Piece::Indicator(_) => Piece::Indicator(Tone::of(self.circuit.level(cell))),
            Piece::Gate(g, _, front) => Piece::Gate(g, look(), front),
            Piece::Chip { front, .. } => Piece::Chip {
                set: self.chips.has(cell),
                front,
            },
            other => other,
        })
    }

    /// 有活动的件排队等着核对外观。
    pub(crate) fn note_activity(&mut self) {
        for a in self.circuit.take_activity() {
            if let Some(s) = self.shown.get_mut(&a.cell) {
                s.busy = a.busy;
            }
            self.enqueue(a.cell);
        }
    }

    /// 更新外观：只看排着队的件，一次最多换 [`LOOK_BUDGET`] 格。
    pub(crate) fn look(&mut self, writes: &mut BTreeMap<Cell, Piece>) {
        let mut left = LOOK_BUDGET;
        while left > 0 {
            let Some(cell) = self.queue.pop_front() else {
                break;
            };
            let Some(s) = self.shown.get_mut(&cell) else {
                continue;
            };
            s.queued = false;
            if !s.loaded {
                continue;
            }
            let piece = s.piece;
            if let Piece::Door { upper, .. } = piece {
                left -= usize::from(self.swing(lower_half(cell, upper), writes));
                continue;
            }
            match self.wanted(cell).filter(|w| *w != piece) {
                Some(want) => {
                    writes.insert(cell, want);
                    left -= 1;
                }
                None => {
                    writes.remove(&cell);
                }
            }
        }
    }

    /// 门只在信号出现或消失时动作，平时仍可以用手开关。
    /// 两半不一致时（另一半当时没载入）对齐到信号。返回有没有动。
    fn swing(&mut self, lower: Cell, writes: &mut BTreeMap<Cell, Piece>) -> bool {
        let halves = [(lower, false), ([lower[0], lower[1] + 1, lower[2]], true)];
        let open = halves.iter().any(|h| self.circuit.level(h.0) > 0);
        let edge = if open {
            self.doors.insert(lower)
        } else {
            self.doors.remove(&lower)
        };
        let half = |c| self.shown.get(&c).filter(|s| s.loaded).map(|s| s.piece);
        let is_open = |p| match p {
            Some(Piece::Door { open, .. }) => Some(open),
            _ => None,
        };
        let states = halves.map(|h| is_open(half(h.0)));
        let torn = matches!(states, [Some(a), Some(b)] if a != b);
        let moved = self.retry.remove(&lower) || edge || torn;
        if moved {
            for (cell, upper) in halves {
                let now = half(cell);
                if now == Some(Piece::Door { upper, open: !open }) {
                    writes.insert(cell, Piece::Door { upper, open });
                } else {
                    writes.remove(&cell);
                }
            }
        }
        moved
    }
}
