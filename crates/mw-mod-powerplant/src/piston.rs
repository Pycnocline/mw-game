//! 小型蒸汽机的运转：进汽口给蒸汽，能量口发电，乏汽不回收。
//!
//! 换算账在 `mw_thermal::Engine`（每 4 毫升蒸汽换 1 单位）。按整拍推进，每拍只取整毫升的蒸汽，
//! 所以设备里不留零头，存档只需拍子和额定功率。

use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_thermal::power_steam_boilers_later::{Engine, STEAM_PER_UNIT_ML};

/// 零、一、二档的额定功率（单位/秒）。
const RATED: [u64; 3] = [10, 30, 90];

/// 小型蒸汽机的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piston {
    rated: u64,
    beat: Beat,
}

impl Piston {
    /// 控制器档位 0 至 2 的新机。
    pub fn new(tier: u8) -> Self {
        Self {
            rated: RATED[usize::from(tier.min(2))],
            beat: Beat::default(),
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (wait, rest) = bytes.split_first_chunk::<8>()?;
        let rated = u64::from_le_bytes(rest.try_into().ok()?);
        Some(Self {
            rated: RATED.contains(&rated).then_some(rated)?,
            beat: Beat::from_wait(u64::from_le_bytes(*wait))?,
        })
    }
}

impl Device for Piston {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let beats = self.beat.pass(r.dt_ms);
        let Some(steam) = r.ids.fluid("steam") else {
            return Supply::Fuel(0);
        };
        let load = self.rated.min(r.cap);
        let mut engine = Engine::new(self.rated);
        let mut out = 0u64;
        for _ in 0..beats {
            // 一毫升蒸汽换 250 毫单位；按蒸汽、缓冲空位和负载三者最小的整毫升取。
            let want = (load * BEAT_MS).min(r.room_mu - out);
            let held = u64::from(r.ports.fluid_in(Role::FluidIn, steam));
            let ml = held.min(want / (1000 / STEAM_PER_UNIT_ML));
            let (mu, used) = engine.advance(BEAT_MS, load, ml);
            if let Ok(used @ 1..) = u32::try_from(used) {
                r.ports.drain_fluid(Role::FluidIn, steam, used);
            }
            out += mu;
        }
        Supply::Fuel(out)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        (ports.fluid_in(Role::FluidIn, ids.fluid("steam")?) == 0).then_some(Stall::NoSteam)
    }

    fn save(&self) -> Vec<u8> {
        [self.beat.wait_ms(), self.rated]
            .map(u64::to_le_bytes)
            .concat()
    }
}
