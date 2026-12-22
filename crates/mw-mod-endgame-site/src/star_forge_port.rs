//! 熔炉的一个口：记位置，晚些时候接上那里的机器。

use mw_machine::{Factory, Machine};
use mw_world::BlockPos;
use std::sync::{RwLock, Weak};

/// 六个口在数组里的序号。
pub(crate) const FUEL: usize = 0;
pub(crate) const ITEM_IN: usize = 1;
pub(crate) const HOT_OUT: usize = 2;
pub(crate) const FLUID_IN: usize = 3;
pub(crate) const MOLTEN_OUT: usize = 4;
pub(crate) const PLASMA_OUT: usize = 5;
pub(crate) const COUNT: usize = 6;
/// 与序号同序的蓝图键。
pub(crate) const KEYS: [&str; COUNT] = [
    "@fuel_port",
    "@item_in",
    "@hot_out",
    "@fluid_in",
    "@molten_out",
    "@plasma_out",
];

#[derive(Default)]
pub(crate) struct Port {
    pos: Option<BlockPos>,
    machine: Option<Weak<RwLock<Machine>>>,
}

impl Port {
    pub fn set(&mut self, pos: Option<BlockPos>) {
        if self.pos != pos {
            *self = Self { pos, machine: None };
        }
    }

    pub fn relink(&mut self, factory: &Factory) {
        if self.machine.as_ref().is_some_and(|w| w.strong_count() > 0) {
            return;
        }
        self.machine = self
            .pos
            .and_then(|pos| factory.machines.machine_at(pos))
            .and_then(|id| factory.plant.machine_handle(id));
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Machine) -> R) -> Option<R> {
        let m = self.machine.as_ref()?.upgrade()?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }

    /// 往口上的储罐里灌，返回灌进去的量。
    pub fn pour(&self, fluid: u32, ml: u64) -> u64 {
        let put = self.with(|m| {
            let mut left = ml;
            for t in &m.tanks_out {
                let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                if left > 0 && t.contents().is_none_or(|(f, _)| f == fluid) {
                    let room = u64::from(t.space()).min(left) as u32;
                    left -= u64::from(t.fill(fluid, room).unwrap_or(0));
                }
            }
            ml - left
        });
        put.unwrap_or(0)
    }

    /// 从口上的储罐整批取料：最多 `max` 批，每批 `each` 毫升，返回取到的批数。
    pub fn draw_batches(&self, fluid: u32, each: u32, max: u32) -> u32 {
        let got = self.with(|m| {
            let mut taken = 0;
            for t in &m.tanks_in {
                let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                if let Some((_, have)) = t.contents().filter(|&(f, _)| f == fluid) {
                    let n = (have / each).min(max - taken);
                    if n > 0 {
                        t.drain(n * each);
                        taken += n;
                    }
                }
            }
            taken
        });
        got.unwrap_or(0)
    }

    pub fn holds_batch(&self, fluid: u32, each: u32) -> bool {
        self.with(|m| {
            m.tanks_in.iter().any(|t| {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                t.contents().is_some_and(|(f, n)| f == fluid && n >= each)
            })
        }) == Some(true)
    }
}
