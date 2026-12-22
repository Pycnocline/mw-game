//! 等离子涡轮的运转：热等离子从入口进，冷却等离子从出口出，能量走发电口。
//!
//! 换算全在 `mw_reactor::fusion::Turbine`（每毫升等离子按效率折成毫单位，不足一毫升的零头留在内部）。
//! 出力上限取发电口合计与缓冲空位折算的较小者；冷却等离子出口放不下就不进气，缓冲满了也不进气。

use crate::device::{Device, Ids, Run, Supply};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::fusion::{Turbine, PLASMA_TURBINE};

/// 一座等离子涡轮的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlasmaTurbine {
    turbine: Turbine,
}

impl Default for PlasmaTurbine {
    fn default() -> Self {
        Self::new()
    }
}

impl PlasmaTurbine {
    /// 新涡轮。
    pub fn new() -> Self {
        Self {
            turbine: PLASMA_TURBINE,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        Turbine::decode(bytes).ok().map(|turbine| Self { turbine })
    }

    /// 内部涡轮，测试读。
    pub fn turbine(&self) -> &Turbine {
        &self.turbine
    }
}

impl Device for PlasmaTurbine {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let (Some(hot), Some(cooled)) = (r.ids.fluid("hot_plasma"), r.ids.fluid("cooled_plasma"))
        else {
            return Supply::Fuel(0);
        };
        if r.dt_ms == 0 {
            return Supply::Fuel(0);
        }
        let stock = u64::from(r.ports.fluid_in(Role::FluidIn, hot));
        let room = u64::from(r.ports.fluid_space(Role::Plasma, cooled));
        self.turbine.port_cap = (r.room_mu / r.dt_ms)
            .min(r.cap)
            .min(PLASMA_TURBINE.port_cap);
        let (energy, used) = self.turbine.advance(r.dt_ms, stock.min(room));
        // 上限只管这一次推进：缓冲满时它是 0，留在状态里会写出读不回的存档。
        self.turbine.port_cap = PLASMA_TURBINE.port_cap;
        let used = u32::try_from(used).unwrap_or(u32::MAX);
        r.ports.drain_fluid(Role::FluidIn, hot, used);
        r.ports.fill_fluid(Role::Plasma, cooled, used);
        Supply::Fuel(energy)
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        if ports.fluid_in(Role::FluidIn, ids.fluid("hot_plasma")?) == 0 {
            return Some(Stall::NoFuel);
        }
        (ports.fluid_space(Role::Plasma, ids.fluid("cooled_plasma")?) == 0)
            .then_some(Stall::OutputBlocked)
    }

    fn save(&self) -> Vec<u8> {
        self.turbine.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_garbage() {
        let t = PlasmaTurbine::new();
        assert_eq!(PlasmaTurbine::restore(&t.save()), Some(t));
        assert!(PlasmaTurbine::restore(&[9, 9]).is_none());
    }
}
