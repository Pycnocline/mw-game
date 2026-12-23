//! 砖砌锅炉的运转：物料入口收固体燃料，流体入口进水，流体出口出蒸汽，不发电。
//!
//! 升温、耗水耗燃料的账全在 `mw_thermal::Boiler`。这里按整拍推进：每拍先看水和出汽空位，需要烧时从口里
//! 一件件取燃料攒够一拍的热量，没烧完的热量留在设备里。

use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_structure::power_plants::PlantPart;
use mw_thermal::fuel::{heat_of, milli_heat};
use mw_thermal::{brick_boiler, Boiler, BoilerIo};

/// 锅炉烧的固体燃料键，热值高的先烧。
pub(crate) const BOILER_FUELS: [&str; 5] = ["coke", "coal", "charcoal", "peat", "firewood"];

/// 满温时每毫秒每个火箱耗热（毫热），与规则库砖砌锅炉一致。
const MHEAT_PER_BOX_MS: u64 = 40;

/// 砖砌锅炉的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrickBoiler {
    boiler: Boiler,
    beat: Beat,
    /// 已从口里取走、还没烧掉的热量，毫热。
    stock_mheat: u64,
    /// 最近一拍产的蒸汽（毫升/秒），界面读，不进存档。
    made_ml_s: u64,
}

impl Default for BrickBoiler {
    fn default() -> Self {
        Self::new()
    }
}

/// 火箱数，蓝图固定。
fn boxes() -> u32 {
    PlantPart::BoilerFirebox.slots().len() as u32
}

impl BrickBoiler {
    /// 新锅炉，冷的。
    pub fn new() -> Self {
        Self {
            boiler: Boiler::new(brick_boiler(boxes())),
            beat: Beat::default(),
            stock_mheat: 0,
            made_ml_s: 0,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (wait, rest) = bytes.split_first_chunk::<8>()?;
        let (stock, core) = rest.split_first_chunk::<8>()?;
        Some(Self {
            boiler: Boiler::decode(core).ok()?,
            beat: Beat::from_wait(u64::from_le_bytes(*wait))?,
            stock_mheat: u64::from_le_bytes(*stock),
            made_ml_s: 0,
        })
    }

    /// 炉温千分比，测试与界面读。
    pub fn heat_permille(&self) -> u32 {
        self.boiler.heat_permille()
    }

    /// 取燃料直到攒够 `need` 毫热或口里没有了。
    fn stoke(&mut self, r: &Run<'_>, need: u64) {
        for key in BOILER_FUELS {
            let (Some(item), Some(fuel)) = (r.ids.item(key), heat_of(key)) else {
                continue;
            };
            while self.stock_mheat < need && r.ports.take_items(Role::ItemIn, item, 1) == 1 {
                self.stock_mheat += milli_heat(fuel, 1);
            }
        }
    }

    fn step(&mut self, r: &Run<'_>, steam: u32, water: u32) {
        let held = r.ports.fluid_in(Role::FluidIn, water);
        let room = r.ports.fluid_space(Role::FluidOut, steam).min(held);
        let rated = brick_boiler(boxes()).rated_ml_s;
        if room > 0 {
            self.stoke(r, MHEAT_PER_BOX_MS * u64::from(boxes()) * BEAT_MS);
        }
        let out = self.boiler.advance(
            BEAT_MS,
            &BoilerIo {
                water_ml_s: if held > 0 { rated } else { 0 },
                steam_room_ml: u64::from(room),
                steam_wanted_ml_s: rated,
                fuel_mheat: self.stock_mheat,
            },
        );
        self.stock_mheat -= out.fuel_used_mheat;
        self.made_ml_s = out.steam_ml * (1000 / BEAT_MS);
        // 空位按水量和出口折算过，这里取的水、放的汽都装得下。
        if let Ok(ml @ 1..) = u32::try_from(out.steam_ml) {
            r.ports.drain_fluid(Role::FluidIn, water, ml);
            r.ports.fill_fluid(Role::FluidOut, steam, ml);
        }
    }
}

impl Device for BrickBoiler {
    fn run(&mut self, r: Run<'_>) -> Supply {
        if let Some((steam, water)) = r.ids.fluid("steam").zip(r.ids.fluid("water")) {
            for _ in 0..self.beat.pass(r.dt_ms) {
                self.step(&r, steam, water);
            }
        }
        Supply::None {
            running: self.made_ml_s > 0,
        }
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn steam_ml_s(&self) -> u64 {
        self.made_ml_s
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        let water = ids.fluid("water")?;
        let steam = ids.fluid("steam")?;
        if ports.fluid_in(Role::FluidIn, water) == 0 {
            return Some(Stall::NoWater);
        }
        if ports.fluid_space(Role::FluidOut, steam) == 0 {
            return Some(Stall::SteamBlocked);
        }
        let fuel = BOILER_FUELS
            .iter()
            .filter_map(|k| ids.item(k))
            .any(|i| ports.items_in(Role::ItemIn, i) > 0);
        (self.stock_mheat == 0 && !fuel).then_some(Stall::NoFuel)
    }

    fn save(&self) -> Vec<u8> {
        let head = [self.beat.wait_ms(), self.stock_mheat].map(u64::to_le_bytes);
        [&head.concat()[..], &self.boiler.encode()].concat()
    }
}
