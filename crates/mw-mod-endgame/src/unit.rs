//! 复用各设备的电力客户与原生存档格式。设备重建后重新申请功率。
use super::*;
use mw_endgame::{
    catalyst::Forge,
    resolver::{Resolver, Rings, SampleKind, Yield},
    vault_tower::{capacity_units, MAX_LAYERS},
};
use mw_power::{Port, PowerClient};
const PORT: Port = Port {
    node: 0,
    tier: 7,
    width: 1,
    seq: 0,
};

impl Unit {
    pub fn create(args: &[&str]) -> Result<Self, String> {
        Ok(match args {
            ["collector", units] => {
                let n = parse(units)?;
                if !(1..=1024).contains(&n) {
                    return Err("收集单元数超限".into());
                }
                Self::Collector(CollectorUnit::new(PORT, n))
            }
            ["resolver"] => {
                let sample = SampleKind {
                    item: 1,
                    level: 1,
                    yields: vec![Yield { item: 2, full: 15 }],
                };
                let rules = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, sample);
                Self::Resolver(ResolverUnit::new(PORT, rules, 100_000), 0, 0)
            }
            ["catalyst"] => {
                Self::Catalyst(CatalystUnit::new(PORT, Forge::new(1, 1, 5000, 10_000), 50))
            }
            ["tower", layers] => {
                let n = parse(layers)?;
                if !(1..=MAX_LAYERS).contains(&n) {
                    return Err("层数超限".into());
                }
                Self::Tower(Box::new(Tower::new(n, 0)), 0, 0)
            }
            _ => return Err("终局设施型号或参数错误".into()),
        })
    }
    pub fn client(&self) -> Option<&dyn PowerClient> {
        Some(match self {
            Self::Collector(c) => c,
            Self::Resolver(r, ..) => r,
            Self::Catalyst(c) => c,
            Self::Tower(..) => return None,
        })
    }
    pub fn demand(&self, clock: u64) -> u64 {
        match self {
            Self::Tower(_, d, _) => *d,
            _ => self
                .client()
                .unwrap()
                .requests(clock)
                .iter()
                .map(|r| r.demand)
                .sum(),
        }
    }
    pub fn grant(&mut self, clock: u64, power: u64) {
        let client: &mut dyn PowerClient = match self {
            Self::Collector(c) => c,
            Self::Resolver(r, ..) => r,
            Self::Catalyst(c) => c,
            Self::Tower(..) => return,
        };
        let grants: Vec<_> = client
            .requests(clock)
            .iter()
            .map(|r| power.min(r.demand))
            .collect();
        client.step(clock, &grants);
    }
    pub fn status(&self) -> Status {
        match self {
            Self::Collector(c) => Status::Collector(c.clone().take(), c.progress_ms()),
            Self::Resolver(r, ..) => Status::Resolver(
                r.batches_done(),
                r.clone().take_products().values().sum(),
                r.hot_fluid_ml(),
                r.spent_milli(),
            ),
            Self::Catalyst(c) => {
                let f = c.forge();
                Status::Catalyst(
                    f.done,
                    f.waiting,
                    f.in_flight(),
                    f.catalyst_ml,
                    f.residue_ml,
                )
            }
            Self::Tower(t, _, total) => Status::Tower(t.layers(), t.stored_milli(), *total),
        }
    }
    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Collector(c) => w.str("collector").bytes(&c.snapshot()),
            Self::Resolver(r, s, m) => w.str("resolver").u32(*s).u64(*m).bytes(&r.snapshot()),
            Self::Catalyst(c) => w.str("catalyst").bytes(&c.snapshot()),
            Self::Tower(t, d, total) => w
                .str("tower")
                .u8(t.layers())
                .u64(t.stored_milli())
                .u64(*d)
                .u64((*total >> 64) as u64)
                .u64(*total as u64),
        };
    }
    pub fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let kind = r.str()?;
        if kind == "tower" {
            let (layers, stored, d) = (r.u8()?, r.u64()?, r.u64()?);
            if !(1..=MAX_LAYERS).contains(&layers)
                || stored > capacity_units(layers) * 1000
                || d > u64::from(u32::MAX)
            {
                return Err("储能塔存档越界".into());
            }
            let mut t = Tower::new(layers, stored / 1000);
            // 规则库初值按单位给出，补回不足一单位的毫单位余量。
            t.step(1, stored % 1000, 0);
            let total = (u128::from(r.u64()?) << 64) | u128::from(r.u64()?);
            return Ok(Self::Tower(Box::new(t), d, total));
        }
        let mut out = if kind == "collector" {
            Self::create(&[kind, "1"])?
        } else {
            Self::create(&[kind])?
        };
        match &mut out {
            Self::Collector(c) => c.restore(r.bytes()?)?,
            Self::Resolver(u, s, m) => {
                *s = r.u32()?;
                *m = r.u64()?;
                u.restore(r.bytes()?)?;
            }
            Self::Catalyst(c) => c.restore(r.bytes()?)?,
            Self::Tower(..) => unreachable!(),
        }
        Ok(out)
    }
}
