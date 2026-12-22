//! 整机汽轮机组的运转：四个进汽口收汽，冷凝水从低压缸下面出，能量走发电机两侧的发电口。
//!
//! 蒸汽与效率的账在 `mw_thermal::Turbine`，叶轮是固定的 [`GRAND_ROTOR`]，不磨损、不用装。
//! 蒸汽里没变成电的热是余热：侧面的冷水入口有水、温水出口有空位时，用它把冷水烧成温水；
//! 没接或接不过来的照旧从冷却塔散掉，不影响发电。
//! 和池式大堆芯一样按固定的节拍运转，推进的步长不影响结果。

use crate::balance::{STEAM_ML_PER_HEAT, WARM_ML_PER_UNIT};
use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_thermal::power_large_turbines::{clamp_valve_ml_s, valve_default_ml_s, valve_max_ml_s};
use mw_thermal::{Turbine, TurbineIo, GRAND_ROTOR};

/// 存档里余热零头的上限（毫单位），再大就是坏档。
const SPARE_LIMIT: i64 = 10_000;

/// 整机汽轮机组的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrandTurbine {
    turbine: Turbine,
    beat: Beat,
    /// 进汽阀（毫升/秒）。
    valve: u64,
    /// 还没用掉的余热（毫单位），不满 1 毫升温水的零头；汽和电的零头错开时会略小于零。
    spare_mu: i64,
}

impl Default for GrandTurbine {
    fn default() -> Self {
        Self::new()
    }
}

impl GrandTurbine {
    /// 新机，进汽阀在最佳进汽量。
    pub fn new() -> Self {
        Self {
            turbine: Turbine::new(GRAND_ROTOR),
            beat: Beat::default(),
            valve: valve_default_ml_s(&GRAND_ROTOR),
            spare_mu: 0,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (wait, rest) = bytes.split_first_chunk::<8>()?;
        let (valve, rest) = rest.split_first_chunk::<8>()?;
        let (spare, turbine) = rest.split_first_chunk::<8>()?;
        let spare_mu = i64::from_le_bytes(*spare);
        let valve = u64::from_le_bytes(*valve);
        let turbine = Turbine::decode(turbine).ok()?;
        let ours = turbine.rotor() == GRAND_ROTOR
            && valve <= valve_max_ml_s(&GRAND_ROTOR)
            && spare_mu.abs() < SPARE_LIMIT;
        ours.then_some(Self {
            turbine,
            beat: Beat::from_wait(u64::from_le_bytes(*wait))?,
            valve,
            spare_mu,
        })
    }

    /// 走一拍，返回发出的能量（毫单位）；`room_mu` 是缓冲还放得下的能量。
    fn step(&mut self, r: &Run<'_>, room_mu: u64, steam: u32, water: u32) -> u64 {
        let io = TurbineIo {
            valve_ml_s: self.valve,
            steam_in_tank_ml: u64::from(r.ports.fluid_in(Role::SteamIn, steam)),
            upstream_ml_s: 0,
            load_units_s: (room_mu / BEAT_MS).min(r.cap),
            port_cap: r.cap,
            water_room_ml: u64::from(r.ports.fluid_space(Role::Condensate, water)),
        };
        let out = self.turbine.advance(BEAT_MS, &io);
        let ml = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        r.ports
            .drain_fluid(Role::SteamIn, steam, ml(out.steam_used_ml));
        r.ports
            .fill_fluid(Role::Condensate, water, ml(out.water_out_ml));
        self.warm(r, out.steam_used_ml, out.energy_mu, water);
        out.energy_mu.min(room_mu)
    }

    /// 用这一拍的余热烧温水：用汽带来的热减去发出的电，换多少由冷水和温水出口的空位决定。
    fn warm(&mut self, r: &Run<'_>, steam_ml: u64, energy_mu: u64, water: u32) {
        let heat_mu = steam_ml * 1_000 / STEAM_ML_PER_HEAT;
        self.spare_mu += heat_mu as i64 - energy_mu as i64;
        let could = u64::try_from(self.spare_mu).unwrap_or(0) * WARM_ML_PER_UNIT / 1_000;
        if could == 0 {
            return;
        }
        // 整毫升的热当拍要么换成温水，要么散掉，只有零头留到下一拍。
        self.spare_mu -= (could * 1_000 / WARM_ML_PER_UNIT) as i64;
        let Some(warm) = r.ids.fluid("warm_water") else {
            return;
        };
        let ml = r
            .ports
            .fluid_in(Role::FluidIn, water)
            .min(r.ports.fluid_space(Role::FluidOut, warm))
            .min(u32::try_from(could).unwrap_or(u32::MAX));
        r.ports.drain_fluid(Role::FluidIn, water, ml);
        r.ports.fill_fluid(Role::FluidOut, warm, ml);
    }
}

/// 汽轮机停着的原因，大小机组共用：进汽阀关了、没有蒸汽，或冷凝水排不出去。
pub(crate) fn steam_stall(valve: u64, ports: &Ports, ids: &Ids) -> Option<Stall> {
    if valve == 0 {
        Some(Stall::TurnedOff)
    } else if ports.fluid_in(Role::SteamIn, ids.fluid("steam")?) == 0 {
        Some(Stall::NoSteam)
    } else if ports.fluid_space(Role::Condensate, ids.fluid("water")?) == 0 {
        Some(Stall::CondensateBlocked)
    } else {
        None
    }
}

impl Device for GrandTurbine {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let beats = self.beat.pass(r.dt_ms);
        let mut made = 0;
        if let Some((steam, water)) = r.ids.fluid("steam").zip(r.ids.fluid("water")) {
            for _ in 0..beats {
                made += self.step(&r, r.room_mu - made, steam, water);
            }
        }
        Supply::Fuel(made)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn set_valve(&mut self, ml_s: u64) -> bool {
        self.valve = clamp_valve_ml_s(&GRAND_ROTOR, ml_s);
        true
    }

    fn valve_range(&self) -> Option<(u64, u64, u64)> {
        Some((
            self.valve,
            valve_default_ml_s(&GRAND_ROTOR),
            valve_max_ml_s(&GRAND_ROTOR),
        ))
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        steam_stall(self.valve, ports, ids)
    }

    fn save(&self) -> Vec<u8> {
        let mut out = self.beat.wait_ms().to_le_bytes().to_vec();
        out.extend(self.valve.to_le_bytes());
        out.extend(self.spare_mu.to_le_bytes());
        out.extend(self.turbine.encode());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_other_rotors() {
        let mut t = GrandTurbine::new();
        assert!(t.set_valve(20_000));
        t.beat.pass(70);
        t.spare_mu = -450;
        assert_eq!(GrandTurbine::restore(&t.save()).unwrap(), t);
        // 装着小机组叶轮的账本不是这台机器的。
        t.turbine = Turbine::new(mw_thermal::ROTORS[0]);
        assert!(GrandTurbine::restore(&t.save()).is_none());
        assert!(GrandTurbine::restore(&[0; 5]).is_none());
        let mut hot = GrandTurbine::new();
        hot.spare_mu = SPARE_LIMIT;
        assert!(GrandTurbine::restore(&hot.save()).is_none());
    }
}
