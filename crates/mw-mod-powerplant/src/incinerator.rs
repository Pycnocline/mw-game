//! 大型焚烧炉的运转：从物料入口取固体废料、从流体入口取废溶剂，一份一份烧，出灰进出料口。
//!
//! 热值、效率与灰比例取自 `mw_reactor::power_waste_to_power`。烧一份废料得到的能量先进入内部的“炉中余热”，
//! 再按发电口上限放进发电缓冲，所以烧多快只取决于游戏时间与缓冲空位，与调用频率无关。
//! 一次只取一份：炉中余热放完才取下一份，口里的存量因此不随调用拆分而变。

use crate::device::{Device, Ids, Run, Supply};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::power_waste_to_power as w;

/// 一次取用的流体量：废溶剂按 100 毫升一份计。
const LIQUID_PORTION_ML: u32 = 100;

/// 固体废料从高热值到低热值的取用顺序键。
const SOLIDS: [&str; 4] = ["plastic_scrap", "tar_residue", "sludge_cake", "straw"];

/// 大型焚烧炉的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Incinerator {
    /// 已取走、还没放出的炉中余热，毫单位。
    stock_mu: u64,
    /// 已烧固体份数里还没凑满一份灰的零头。
    ash_carry: u64,
    /// 已产出、还没放进出料口的灰。
    ash_owed: u64,
}

impl Incinerator {
    /// 新炉，空的。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let word = |i: usize| {
            Some(u64::from_le_bytes(
                bytes.get(i * 8..i * 8 + 8)?.try_into().ok()?,
            ))
        };
        (bytes.len() == 24).then_some(Self {
            stock_mu: word(0)?,
            ash_carry: word(1).filter(|&c| c < w::SOLIDS_PER_ASH)?,
            ash_owed: word(2)?,
        })
    }

    /// 炉中余热（毫单位），测试与界面读。
    pub fn stock_mu(&self) -> u64 {
        self.stock_mu
    }

    /// 还没放进出料口的灰。
    pub fn ash_owed(&self) -> u64 {
        self.ash_owed
    }

    fn flush_ash(&mut self, r: &Run<'_>) {
        if self.ash_owed == 0 {
            return;
        }
        let Some(ash) = r.ids.item("ash") else {
            self.ash_owed = 0;
            return;
        };
        let n = u32::try_from(self.ash_owed).unwrap_or(u32::MAX);
        self.ash_owed -= u64::from(r.ports.put_items(Role::ItemOut, ash, n));
    }

    /// 取下一份废料，返回它的毫单位热量；口里没有可烧的、或出灰口堵了，返回 `None`。
    fn pull(&mut self, r: &Run<'_>) -> Option<u64> {
        let mu = |id: &str, amount: u64| {
            let waste = w::waste(id)?;
            Some(w::energy_units(w::LARGE_INCINERATOR, waste, amount) * 1000)
        };
        if self.ash_owed == 0 {
            for key in SOLIDS {
                let Some(item) = r.ids.item(key) else {
                    continue;
                };
                if r.ports.take_items(Role::ItemIn, item, 1) == 1 {
                    self.ash_carry += 1;
                    if self.ash_carry == w::SOLIDS_PER_ASH {
                        self.ash_carry = 0;
                        self.ash_owed += 1;
                    }
                    return mu(&format!("base:{key}"), 1);
                }
            }
        }
        let solvent = r.ids.fluid("waste_solvent")?;
        let ml = LIQUID_PORTION_ML;
        (r.ports.fluid_in(Role::FluidIn, solvent) >= ml
            && r.ports.drain_fluid(Role::FluidIn, solvent, ml) == ml)
            .then(|| mu("base:waste_solvent", u64::from(ml)))
            .flatten()
    }
}

impl Device for Incinerator {
    fn run(&mut self, r: Run<'_>) -> Supply {
        self.flush_ash(&r);
        let cap_mu = u128::from(r.cap) * u128::from(r.dt_ms);
        let mut budget = u64::try_from(cap_mu).unwrap_or(u64::MAX).min(r.room_mu);
        let mut out = 0;
        while budget > 0 {
            if self.stock_mu == 0 {
                match self.pull(&r) {
                    Some(mu) => self.stock_mu = mu,
                    None => break,
                }
            }
            let give = self.stock_mu.min(budget);
            self.stock_mu -= give;
            budget -= give;
            out += give;
            self.flush_ash(&r);
        }
        Supply::Fuel(out)
    }

    fn stall(&self, _ports: &Ports, _ids: &Ids) -> Option<Stall> {
        (self.stock_mu == 0).then_some(match self.ash_owed {
            0 => Stall::NoFuel,
            _ => Stall::OutputBlocked,
        })
    }

    fn save(&self) -> Vec<u8> {
        [self.stock_mu, self.ash_carry, self.ash_owed]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }
}
