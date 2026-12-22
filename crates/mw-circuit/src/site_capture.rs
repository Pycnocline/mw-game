//! 框选：把世界里的一块电路抄成图纸，不改动世界。

use crate::piece::{Gate, Piece, Switch};
use crate::sheet::{Pin, Sheet, SheetError, SHEET_CELLS, SHEET_SIDE};
use crate::site::Site;
use mw_signal::{Cell, Dir, Part};

impl Site {
    /// 把 `min` 到 `max`（两端都算）框里的电路抄成图纸，给正面朝 `front` 的芯片用。不改动世界。
    ///
    /// 只抄信号线、元件和开着的拉杆，灯、门和机器略过。
    pub fn capture(&mut self, min: Cell, max: Cell, front: u8) -> Result<Vec<u8>, SheetError> {
        let size: [i64; 3] = std::array::from_fn(|k| i64::from(max[k]) - i64::from(min[k]) + 1);
        let fits = size
            .iter()
            .all(|&n| (1..=i64::from(SHEET_SIDE)).contains(&n));
        if !fits || size.iter().product::<i64>() > SHEET_CELLS {
            return Err(SheetError::TooBig);
        }
        self.circuit.settle();
        let inside = |c: Cell| (0..3).all(|k| (min[k]..=max[k]).contains(&c[k]));
        let local = |c: Cell| std::array::from_fn(|k| c[k].wrapping_sub(min[k]) + 1);
        let (mut parts, mut lit, mut pins) = (Vec::new(), Vec::new(), Vec::new());
        for x in min[0]..=max[0] {
            for y in min[1]..=max[1] {
                for z in min[2]..=max[2] {
                    let cell = [x, y, z];
                    let shown = self.shown.get(&cell).filter(|s| s.loaded);
                    let piece = shown.map(|s| s.piece);
                    if piece.is_none() && self.is_hidden(cell) {
                        return Err(SheetError::Unloaded(cell));
                    }
                    match piece {
                        Some(Piece::Chip { .. }) => return Err(SheetError::Nested(cell)),
                        Some(Piece::Switch(Switch::Lever, true)) => lit.push(local(cell)),
                        _ => {}
                    }
                    let Some(part @ (Part::Wire { .. } | Part::Gate { .. })) =
                        self.circuit.part(cell)
                    else {
                        continue;
                    };
                    parts.push((local(cell), part));
                    let Some(Piece::Gate(Gate::Pin, _, pin)) = piece else {
                        continue;
                    };
                    let ends = [(pin, false), ((pin + 2) & 3, true)]
                        .map(|(dir, out)| (dir, out, Dir::ALL[usize::from(dir)].from(cell)));
                    let mut outside = ends.into_iter().filter(|e| !inside(e.2));
                    if let Some((dir, out, at)) = outside.next() {
                        if outside.next().is_some() {
                            return Err(SheetError::ThinPin(cell));
                        }
                        pins.push(Pin {
                            side: (dir + 4 - (front & 3)) & 3,
                            out,
                            cell: local(at),
                        });
                    }
                }
            }
        }
        Ok(Sheet::new(parts, lit, pins)?.bytes().to_vec())
    }

    /// 有元件、信号源或芯片，但它所在的区块没载入，看不清是什么样子。
    fn is_hidden(&self, cell: Cell) -> bool {
        let part = self.circuit.part(cell);
        matches!(part, Some(Part::Gate { .. } | Part::Source))
            || self.chips.has(cell)
            || self.chips.blank.contains(&cell)
    }
}
