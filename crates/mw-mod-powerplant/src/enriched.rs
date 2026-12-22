//! 富集燃料堆的运转：富集液进燃料口，冷却液、增益液进各自的口，废液出废液口，能量走发电口。
//!
//! 燃烧账全在 `mw_reactor::enriched::Reactor`（按微升预留、零头留在内部）。口里的罐按毫升计，
//! 这里把每次用掉的微升记在“欠账”里，攒够整毫升才真的从口里抽走或放进去，所以口里的存量
//! 与调用频率无关。按需发电：出力上限取发电口合计与缓冲空位折算的较小者，缓冲满了就不烧。
//! 换了富集液档位或增益液有无，内部零头（不足 1 微升的燃料账）随新堆重来。

use crate::device::{Device, Ids, Run, Supply};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::enriched::{Reactor, FUELS, OUTPUT_CAP};

/// 富集液流体键，与 `FUELS` 同序（档位升序）。
pub const FUEL_KEYS: [&str; 4] = [
    "enriched_fuel_t1",
    "enriched_fuel_t2",
    "enriched_fuel_t3",
    "enriched_fuel_t4",
];

/// 微升与毫升的换算。
const UL: u64 = 1000;

/// 一座富集燃料堆的状态。
#[derive(Clone, Debug, Default)]
pub struct EnrichedReactor {
    reactor: Option<Reactor>,
    /// 已用掉、还没从口里抽走（或放进废液口）的微升：燃料、冷却液、增益液、废液。
    owed_ul: [u64; 4],
}

impl EnrichedReactor {
    /// 新堆，什么都没烧过。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        match *bytes.first()? {
            0 if bytes.len() == 33 => Some(Self {
                reactor: None,
                owed_ul: owed(&bytes[1..])?,
            }),
            1 if bytes.len() > 33 => Some(Self {
                reactor: Some(Reactor::decode(&bytes[33..]).ok()?),
                owed_ul: owed(&bytes[1..33])?,
            }),
            _ => None,
        }
    }

    /// 四项欠账（微升），测试读。
    pub fn owed_ul(&self) -> [u64; 4] {
        self.owed_ul
    }
}

fn owed(b: &[u8]) -> Option<[u64; 4]> {
    let mut out = [0u64; 4];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u64::from_le_bytes(b.get(i * 8..i * 8 + 8)?.try_into().ok()?);
    }
    Some(out)
}

impl Device for EnrichedReactor {
    fn run(&mut self, r: Run<'_>) -> Supply {
        if r.dt_ms == 0 {
            return Supply::Fuel(0);
        }
        let (Some(coolant), Some(waste), Some(boost)) = (
            r.ids.fluid("reactor_coolant"),
            r.ids.fluid("inert_waste_liquid"),
            r.ids.fluid("reactor_booster"),
        ) else {
            return Supply::Fuel(0);
        };
        let Some((tier, fuel)) = (0..FUELS.len()).rev().find_map(|i| {
            let id = r.ids.fluid(FUEL_KEYS[i])?;
            (r.ports.fluid_in(Role::FluidIn, id) > 0).then_some((i, id))
        }) else {
            return Supply::Fuel(0);
        };
        let booster = r.ports.fluid_in(Role::Booster, boost) > 0;
        if self.reactor.as_ref().is_none_or(|x| !x.is(tier, booster)) {
            self.reactor = Some(Reactor::new(tier, booster));
            self.owed_ul[0] = 0;
            self.owed_ul[2] = 0;
        }
        let reactor = self.reactor.as_mut().expect("刚建好");
        let have = |ml: u32, owed: u64| (u64::from(ml) * UL).saturating_sub(owed);
        let t = reactor.tanks_mut();
        t.fuel_ul = have(r.ports.fluid_in(Role::FluidIn, fuel), self.owed_ul[0]);
        t.coolant_ul = have(r.ports.fluid_in(Role::Coolant, coolant), self.owed_ul[1]);
        t.booster_ul = have(r.ports.fluid_in(Role::Booster, boost), self.owed_ul[2]);
        t.waste_room_ul = have(r.ports.fluid_space(Role::Waste, waste), self.owed_ul[3]);
        let before = [t.fuel_ul, t.coolant_ul, t.booster_ul];
        let demand = (r.room_mu / r.dt_ms).min(r.cap).min(OUTPUT_CAP);
        let out = reactor.advance(r.dt_ms, demand, OUTPUT_CAP * 10);
        let t = reactor.tanks();
        let used = [
            before[0] - t.fuel_ul,
            before[1] - t.coolant_ul,
            before[2] - t.booster_ul,
        ];
        for (o, u) in self.owed_ul.iter_mut().zip(used) {
            *o += u;
        }
        // 废液与燃料同体积。
        self.owed_ul[3] += used[0];
        let take = |owed: u64| u32::try_from(owed / UL).unwrap_or(u32::MAX);
        let got = r
            .ports
            .drain_fluid(Role::FluidIn, fuel, take(self.owed_ul[0]));
        self.owed_ul[0] -= u64::from(got) * UL;
        let got = r
            .ports
            .drain_fluid(Role::Coolant, coolant, take(self.owed_ul[1]));
        self.owed_ul[1] -= u64::from(got) * UL;
        if booster {
            let got = r
                .ports
                .drain_fluid(Role::Booster, boost, take(self.owed_ul[2]));
            self.owed_ul[2] -= u64::from(got) * UL;
        }
        let put = r
            .ports
            .fill_fluid(Role::Waste, waste, take(self.owed_ul[3]));
        self.owed_ul[3] -= u64::from(put) * UL;
        Supply::Fuel(out.energy_mu)
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        let has = |role, key| ids.fluid(key).is_some_and(|f| ports.fluid_in(role, f) > 0);
        if !FUEL_KEYS.iter().any(|k| has(Role::FluidIn, k)) {
            Some(Stall::NoFuel)
        } else if !has(Role::Coolant, "reactor_coolant") {
            Some(Stall::NoCoolant)
        } else if ports.fluid_space(Role::Waste, ids.fluid("inert_waste_liquid")?) == 0 {
            Some(Stall::OutputBlocked)
        } else {
            None
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut v = vec![u8::from(self.reactor.is_some())];
        for o in self.owed_ul {
            v.extend(o.to_le_bytes());
        }
        if let Some(r) = &self.reactor {
            v.extend(r.encode());
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_garbage() {
        let mut e = EnrichedReactor::new();
        e.owed_ul = [1, 2, 3, 4];
        assert_eq!(
            EnrichedReactor::restore(&e.save()).unwrap().owed_ul(),
            [1, 2, 3, 4]
        );
        e.reactor = Some(Reactor::new(2, true));
        let back = EnrichedReactor::restore(&e.save()).unwrap();
        assert!(back.reactor.is_some_and(|r| r.is(2, true)));
        assert!(EnrichedReactor::restore(&[0, 1]).is_none());
        assert!(EnrichedReactor::restore(&[]).is_none());
    }
}
