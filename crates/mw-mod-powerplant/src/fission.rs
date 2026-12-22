//! 裂变堆芯的运转：堆芯井布局决定出力与发热，规则全在 `mw_reactor::fission::Core`。
//!
//! 堆芯不看缓冲：燃料棒烧多快只取决于游戏时间和堆壳温度，缓冲放不下的电就丢掉，
//! 所以同样的输入在不同步长下得到同样的堆芯状态。
//!
//! 装了蒸汽口时，散热片带不走的热先拿去烧蒸汽：进水口有水、蒸汽口罐里有空位才烧，水和蒸汽等量。
//! 已经取走、还不够 1 毫升蒸汽的热记在 `carry`，随存档走，所以热量一点不丢。

use crate::balance::{STEAM_ML_PER_HEAT, STEAM_PORT_HEAT_PER_S};
use crate::device::{Device, Ids, Run, Supply};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::fission::{Cell, Core, Layout, SteamDraw, COLS};

/// 堆芯账本的热量单位：1 热 = 24,000 个 1/24 毫热。
const HEAT_X24: u64 = 24_000;
/// 烧 1 毫升蒸汽要的热。
const ML_X24: u64 = HEAT_X24 / STEAM_ML_PER_HEAT;
/// 一个蒸汽口每毫秒最多取的热。
const PORT_X24_PER_MS: u64 = STEAM_PORT_HEAT_PER_S * HEAT_X24 / 1000;

/// 裂变堆芯的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FissionCore {
    core: Core,
    /// 蒸汽口已取走、还没凑满 1 毫升蒸汽的热。
    carry: u64,
    /// 上次推进时蒸汽口每毫秒最多取的热；由口数决定，不进存档。
    draw_per_ms: u64,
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
            carry: 0,
            draw_per_ms: 0,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (carry, core) = bytes.split_first_chunk::<8>()?;
        let carry = u64::from_le_bytes(*carry);
        let core = Core::decode(core).ok()?;
        (carry < ML_X24).then_some(Self {
            core,
            carry,
            draw_per_ms: 0,
        })
    }

    /// 内部堆芯，测试与界面读。
    pub fn core(&self) -> &Core {
        &self.core
    }
}

impl Device for FissionCore {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let ports = r.ports.count(Role::SteamOut) as u64;
        self.draw_per_ms = ports * PORT_X24_PER_MS;
        let fluids = r.ids.fluid("steam").zip(r.ids.fluid("water"));
        let ml = fluids.map_or(0, |(steam, water)| {
            r.ports
                .fluid_space(Role::SteamOut, steam)
                .min(r.ports.fluid_in(Role::FluidIn, water))
        });
        let step = self.core.advance_with_steam(
            r.dt_ms,
            SteamDraw {
                max_per_ms_x24: self.draw_per_ms,
                budget_x24: (u64::from(ml) * ML_X24).saturating_sub(self.carry),
            },
        );
        let heat = self.carry + step.steam_heat_x24;
        self.carry = heat % ML_X24;
        // 热预算由水量和空位折算而来，所以这里取的水、放的汽都一定装得下。
        if let (Some((steam, water)), Ok(ml @ 1..)) = (fluids, u32::try_from(heat / ML_X24)) {
            r.ports.drain_fluid(Role::FluidIn, water, ml);
            r.ports.fill_fluid(Role::SteamOut, steam, ml);
        }
        Supply::Fuel(step.energy_mu.min(r.room_mu))
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.core
            .next_event_with_steam_ms(self.draw_per_ms)
            .map(|d| now_ms.saturating_add(d.max(1)))
    }

    fn set_cell(&mut self, index: usize, cell: Cell, fresh: bool) {
        self.core.place(index / COLS, index % COLS, cell, fresh);
    }

    fn rod_life(&self, row: usize, col: usize) -> Option<u64> {
        self.core.life_half_ms(row, col)
    }

    fn stall(&self, _ports: &Ports, _ids: &Ids) -> Option<Stall> {
        let live = self.core.layout().live_rods();
        let any = live.iter().flatten().any(|on| *on);
        (!any).then_some(Stall::NoFuel)
    }

    fn save(&self) -> Vec<u8> {
        [&self.carry.to_le_bytes()[..], &self.core.encode()].concat()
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
        // 不够 1 毫升的零头随存档走；够 1 毫升的零头不可能出现，当坏档。
        f.carry = ML_X24 - 1;
        assert_eq!(FissionCore::restore(&f.save()).unwrap(), f);
        f.carry = ML_X24;
        assert!(FissionCore::restore(&f.save()).is_none());
    }
}
