//! 聚变环的运转：先从电网取电充到启动能量，再靠维持电力和甲、乙聚变料出热等离子。
//!
//! 能量与批次账全在 `mw_reactor::fusion::Ring`；这里只做口、电网需求和存档。环是电网里的**负载**：
//! 每个能量口向电网申请一份功率（充电时按口额定功率，运转时按维持功率均分），电网授予多少，
//! 设备下次推进时就按多少供电。电网授予的功率每次求解才变，所以设备也在求解边界推进，
//! 同样的输入在不同更新频率下得到同样的状态。

use crate::balance::FUSION_RECIPE;
use crate::device::{Device, Run, Supply};
use crate::ports::Role;
use mw_reactor::fusion::RINGS;
use mw_reactor::fusion::{Ring, RingState};
use mw_reactor::power_fusion::RING_SPECS;
use mw_reactor::power_fusion_later::check_ring_magnets;
use mw_structure::power_plants::FUSION_MAGNET_CELLS;

/// 一座聚变环的状态。
#[derive(Clone, Debug)]
pub struct FusionRing {
    /// 第几代环（0 至 2，对应控制器五至七档）。
    gen: usize,
    ring: Ring,
    /// 最近一次推进时电网授予的功率（单位/秒），只用来算下一个事件，不进存档。
    supply: u64,
    /// 四个磁体格是否放齐了与环同级的约束磁体；每次结构复检重读，不进存档。
    magnets_ok: bool,
}

impl FusionRing {
    /// 第 `tier` 档控制器的新环（五至七档，其余按五档）。
    pub fn new(tier: u8) -> Self {
        let gen = usize::from(tier.clamp(5, 7) - 5);
        Self {
            gen,
            ring: Ring::new(gen, FUSION_RECIPE),
            supply: 0,
            magnets_ok: false,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (&gen, rest) = bytes.split_first()?;
        let gen = usize::from(gen);
        (gen < RINGS.len()).then_some(())?;
        Some(Self {
            gen,
            ring: Ring::decode(rest).ok()?,
            supply: 0,
            magnets_ok: false,
        })
    }

    /// 内部的环，测试与界面读。
    pub fn ring(&self) -> &Ring {
        &self.ring
    }
}

impl Device for FusionRing {
    fn run(&mut self, r: Run<'_>) -> Supply {
        let (Some(a), Some(b), Some(hot)) = (
            r.ids.fluid("fusion_feed_a"),
            r.ids.fluid("fusion_feed_b"),
            r.ids.fluid("hot_plasma"),
        ) else {
            return Supply::Fuel(0);
        };
        if r.dt_ms == 0 {
            return Supply::Fuel(0);
        }
        self.supply = r.grid_units;
        if !self.magnets_ok {
            return Supply::Fuel(0);
        }
        let rec = FUSION_RECIPE;
        // 出口放得下几批就最多进几批料。
        let batches = u64::from(r.ports.fluid_space(Role::Plasma, hot)) / rec.plasma_ml;
        let feed =
            |id, per: u64| u64::from(r.ports.fluid_in(Role::FusionFuel, id)).min(batches * per);
        let out = self.ring.advance(
            r.dt_ms,
            r.grid_units,
            feed(a, rec.in_a_ml),
            feed(b, rec.in_b_ml),
        );
        let cap = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        r.ports
            .drain_fluid(Role::FusionFuel, a, cap(out.feed_a_used_ml));
        r.ports
            .drain_fluid(Role::FusionFuel, b, cap(out.feed_b_used_ml));
        r.ports
            .fill_fluid(Role::Plasma, hot, cap(out.plasma_ml_out));
        Supply::Fuel(0)
    }

    fn demand(&self, cap: u64) -> u64 {
        if !self.magnets_ok {
            return 0;
        }
        let spec = RINGS[self.gen];
        match self.ring.state() {
            RingState::Charging => cap.min(spec.port_cap),
            _ => cap.min(spec.upkeep),
        }
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let spec = RINGS[self.gen];
        let buffer = self.ring.buffer_mu();
        let dt = match self.ring.state() {
            RingState::Charging if self.supply > 0 => {
                (spec.start_mu - buffer).div_ceil(self.supply.min(spec.port_cap))
            }
            RingState::Running if self.supply < spec.upkeep => {
                (buffer - spec.start_mu).div_ceil(spec.upkeep - self.supply)
            }
            _ => return None,
        };
        Some(now_ms.saturating_add(dt.max(1)))
    }

    fn charge(&self) -> Option<(u64, bool)> {
        Some((
            self.ring.buffer_mu(),
            self.ring.state() != RingState::Charging,
        ))
    }

    fn set_magnets(&mut self, magnets: &[&str]) {
        self.magnets_ok = magnets.len() == FUSION_MAGNET_CELLS.len()
            && check_ring_magnets(RING_SPECS[self.gen], magnets).is_ok();
    }

    fn save(&self) -> Vec<u8> {
        let mut v = vec![self.gen as u8];
        v.extend(self.ring.encode());
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_the_tier_picks_the_generation() {
        let f = FusionRing::new(6);
        let back = FusionRing::restore(&f.save()).unwrap();
        assert_eq!(back.gen, 1);
        assert_eq!(back.ring, f.ring);
        assert!(FusionRing::restore(&[9]).is_none());
        assert!(FusionRing::restore(&[]).is_none());
        assert_eq!(FusionRing::new(1).gen, 0);
    }

    #[test]
    fn a_fresh_ring_asks_for_the_full_port_rating_then_only_the_upkeep() {
        let mut f = FusionRing::new(5);
        assert_eq!(f.demand(4_860), 0, "没放磁体的环不取电");
        f.set_magnets(&["base:fusion_magnet_t6"; 4]);
        assert_eq!(f.demand(4_860), 0, "磁体级别不对也不取电");
        f.set_magnets(&["base:fusion_magnet_t5"; 4]);
        assert_eq!(f.demand(4_860), 4_860, "充电时按两个五档口的额定功率");
        assert_eq!(f.demand(100), 100, "口不够就只要口的额定");
    }
}
