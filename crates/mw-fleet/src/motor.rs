//! 电动机要多少电、分到多少电。电从哪来归宿主的工厂，这里只报用量、收结果。

use crate::fleet::{Fleet, State};
use crate::pocket::pocket;
use mw_vehicle::Cell3;
use mw_world::BlockPos;

impl Fleet {
    /// 正在出力的电动机，口袋坐标和此刻要出千分之几的力。松着油门、停稳和冻结的不在内。
    #[must_use]
    pub fn motors(&self) -> Vec<(BlockPos, u32)> {
        let mut out = Vec::new();
        for (&key, berth) in &self.berths {
            let State::Live(id) = berth.state else {
                continue;
            };
            let (cells, effort) = self.physics.motors(id);
            let effort = (effort * 1000.0).round() as u32;
            if effort > 0 {
                let at = |&c: &Cell3| pocket(key, crate::ground::pos(berth.heading.back(c)));
                out.extend(cells.iter().map(|c| (at(c), effort)));
            }
        }
        out
    }

    /// 把电分给电动机。`share` 给出口袋坐标上的那台分到所需电量的千分之几。
    pub fn energize(&mut self, share: impl Fn(BlockPos) -> u32) {
        for (&key, berth) in &self.berths {
            let State::Live(id) = berth.state else {
                continue;
            };
            let at = |&c: &Cell3| pocket(key, crate::ground::pos(berth.heading.back(c)));
            let cells = self.physics.motors(id).0;
            if cells.is_empty() {
                continue;
            }
            let total: u32 = cells.iter().map(|c| share(at(c)).min(1000)).sum();
            self.physics.energize(id, total as f32 / 1000.0);
        }
    }
}
