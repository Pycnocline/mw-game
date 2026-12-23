//! 画面用：带上和爪里的货现在在哪。

use super::Conveyor;
use crate::site::pipes::CargoPlace;
use mw_logistics::conveyor::{Cell, Cells, PERIOD_MS};
use mw_world::{BlockPos, Coord};

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 前面的位子是不是肯定进不去。到头交给存储的那一下看不出来，按能走画。
fn stuck(cells: &Cells, pos: BlockPos, cell: &Cell) -> bool {
    let front = cell.front(pos);
    cells
        .get(&front)
        .is_some_and(|n| n.arm || n.front(front) == pos || n.slots[0].is_some())
}

impl Conveyor {
    /// 所有在带上和爪里的货，按时刻 `now_ms` 画在周期中的位置。
    pub fn cargo_places(&self, now_ms: u64) -> Vec<CargoPlace> {
        let set = self.read();
        let part = (now_ms % PERIOD_MS) as u32;
        let along = |span: u32| part * span / PERIOD_MS as u32;
        let mut out = Vec::new();
        for (&pos, cell) in &set.cells {
            let moving = set.moving.contains(&pos);
            let blocked = stuck(&set.cells, pos, cell);
            for (i, slot) in cell.slots.iter().enumerate() {
                let Some(item) = *slot else { continue };
                let goes = moving
                    && if cell.arm || i == 1 {
                        !blocked
                    } else {
                        cell.slots[1].is_none() || !blocked
                    };
                // 带上每个位子走半格；爪里的货一个周期从身后送到身前。
                let (start, span) = match (cell.arm, i) {
                    (true, _) => (0, 1000),
                    (false, 0) => (0, 500),
                    (false, _) => (500, 500),
                };
                out.push(CargoPlace {
                    cell: arr(pos),
                    from: Some(arr(cell.back(pos))),
                    to: Some(arr(cell.front(pos))),
                    permille: start + if goes { along(span) } else { span * 4 / 5 },
                    rate: if goes {
                        span * 1000 / PERIOD_MS as u32
                    } else {
                        0
                    },
                    item,
                    count: 1,
                });
            }
        }
        out
    }
}
