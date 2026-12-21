//! 裂变堆芯的运转：堆芯井布局决定出力与发热，规则全在 `mw_reactor::fission::Core`。
//!
//! 堆芯不看缓冲：燃料棒烧多快只取决于游戏时间和堆壳温度，缓冲放不下的电就丢掉，
//! 所以同样的输入在不同步长下得到同样的堆芯状态。

use crate::device::{Device, Run, Supply};
use mw_reactor::fission::{Cell, Core, Layout, COLS};

/// 裂变堆芯的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FissionCore {
    core: Core,
}

impl Default for FissionCore {
    fn default() -> Self {
        Self::new()
    }
}

impl FissionCore {
    /// 新堆芯，井里什么都没有。
    pub fn new() -> Self {
        Self {
            core: Core::new(Layout::default()),
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        Core::decode(bytes).ok().map(|core| Self { core })
    }

    /// 内部堆芯，测试与界面读。
    pub fn core(&self) -> &Core {
        &self.core
    }
}

impl Device for FissionCore {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let step = self.core.advance(r.dt_ms);
        Supply::Fuel(step.energy_mu.min(r.room_mu))
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.core
            .next_event_ms()
            .map(|d| now_ms.saturating_add(d.max(1)))
    }

    fn set_cell(&mut self, index: usize, cell: Cell, fresh: bool) {
        self.core.place(index / COLS, index % COLS, cell, fresh);
    }

    fn rod_life(&self, row: usize, col: usize) -> Option<u64> {
        self.core.life_half_ms(row, col)
    }

    fn save(&self) -> Vec<u8> {
        self.core.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_with_a_burning_rod() {
        let mut f = FissionCore::new();
        f.set_cell(12, Cell::Rod, true);
        f.core.advance(5_000);
        let back = FissionCore::restore(&f.save()).unwrap();
        assert_eq!(back, f);
        assert_eq!(back.rod_life(2, 2), Some(14_400_000 - 10_000));
        assert!(FissionCore::restore(&[1, 2, 3]).is_none());
    }
}
