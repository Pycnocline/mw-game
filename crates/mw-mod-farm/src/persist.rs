//! 作物表按存档顺序核对。规则库的 v1 生长记录未暴露温室截止时间，
//! 在版本检查后读取相应字段，避免按外层步长轮询成熟状态。
use crate::{coords, field::Bed, FarmSystem, Pos};
use mw_crops::{GhStock, Greenhouse, Plot, RegenSpot, Soil, Traits};
use mw_genome::{Climate, Dec, Enc};
use std::collections::BTreeMap;

fn growth(d: &mut Dec<'_>, farm: &FarmSystem) -> Result<(u16, Traits, Option<u64>), String> {
    let c = d.u16()?;
    let def = farm.crops.defs.get(c as usize).ok_or("未知农作物编号")?;
    let t = Traits {
        growth: d.u8()?,
        fruit: d.u8()?,
        resist: d.u8()?,
    };
    let stage = d.u8()?;
    if stage == 0 || stage > def.stages {
        return Err("作物阶段非法".into());
    }
    let at = d.u64()?;
    let phase = d.u8()?;
    d.u32()?;
    Ok((c, t, (phase == 1).then_some(at)))
}

fn put(e: &mut Enc, pos: Pos) {
    for v in [pos.x, pos.y, pos.z] {
        coords::put(e, v);
    }
}
/// v1 的格是槽号，v2 的格是三个有符号坐标。
fn take(d: &mut Dec<'_>, version: u32) -> Result<Pos, String> {
    if version == 1 {
        return Ok(Pos::slot(d.u8()?));
    }
    Ok(Pos::new(
        coords::take(d)?,
        coords::take(d)?,
        coords::take(d)?,
    ))
}

type Slots = BTreeMap<usize, (u16, Option<u64>)>;
impl FarmSystem {
    pub(super) fn inspect(&self) -> Result<Slots, String> {
        let mut e = Enc::new();
        self.house.encode(&mut e);
        let bytes = e.finish();
        let mut d = Dec::new(&bytes);
        let version = d.u8()?;
        let slot_count = match (version, d.u8()?) {
            (1, 3) => 8,
            (1, 4) => 32,
            _ => return Err("温室版本或等级非法".into()),
        };
        d.u8()?;
        d.u8()?;
        d.u32()?;
        let mut slots = Slots::new();
        for i in 0..slot_count {
            if d.u8()? == 0 {
                continue;
            }
            let (id, _, deadline) = growth(&mut d, self)?;
            if d.u8()? == 1 {
                d.str()?;
            }
            match d.u8()? {
                0 => (),
                1 => {
                    d.str()?;
                }
                2 => {
                    for _ in 0..d.u8()? {
                        d.u16()?;
                    }
                }
                3 => {
                    d.u32()?;
                }
                4 => {
                    d.u64()?;
                }
                5 => {
                    for _ in 0..d.u32()? {
                        d.str()?;
                        d.u32()?;
                    }
                }
                _ => return Err("未知温室状态".into()),
            }
            slots.insert(i, (id, deadline));
        }
        d.finish()?;
        Ok(slots)
    }
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u64(self.now)
            .u64(self.seed)
            .u16(self.crops.defs.len() as u16);
        for c in &self.crops.defs {
            e.str(&c.id);
        }
        e.u8(self.climate.temp)
            .u8(self.climate.humid)
            .u8(self.watered.into());
        e.u32(self.plots.len() as u32);
        for (&pos, p) in &self.plots {
            let mut inner = Enc::new();
            p.plot.encode(&mut inner);
            put(&mut e, pos);
            e.str(p.below.as_deref().unwrap_or(""))
                .bytes(&inner.finish());
            p.soil.encode(&mut e);
        }
        e.u32(self.sticks.len() as u32);
        for (&pos, &t) in &self.sticks {
            put(&mut e, pos);
            e.u64(t);
        }
        e.u32(self.tilled.len() as u32);
        for (&pos, soil) in &self.tilled {
            put(&mut e, pos);
            soil.encode(&mut e);
        }
        self.house.encode(&mut e);
        self.stock.encode(&mut e);
        for s in self.spots {
            s.encode(&mut e);
        }
        e.u32(self.outputs.len() as u32);
        for (id, n) in &self.outputs {
            e.str(id).u64(*n);
        }
        e.u32(self.seeds.len() as u32);
        for (&(c, g, f, r), &n) in &self.seeds {
            e.u16(c).u8(g).u8(f).u8(r).u64(n);
        }
        e.u8(self.gh_modules.growth)
            .u8(self.gh_modules.harvest.into())
            .u32(self.stock.warm_ml);
        e.finish()
    }
    pub(super) fn decode(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        let mut s = self.clone();
        s.now = d.u64()?;
        if d.u64()? != s.seed || usize::from(d.u16()?) != s.crops.defs.len() {
            return Err("农田种子或作物表不符".into());
        }
        for c in &s.crops.defs {
            if c.id != d.str()? {
                return Err("作物名称表已改变".into());
            }
        }
        s.climate = Climate {
            temp: d.u8()?,
            humid: d.u8()?,
        };
        if s.climate.temp > 4 || s.climate.humid > 2 {
            return Err("气候越界".into());
        }
        s.watered = match d.u8()? {
            0 => false,
            1 => true,
            _ => return Err("供水状态错误".into()),
        };
        s.plots.clear();
        s.tilled.clear();
        let count = if version == 1 {
            d.u16()?.into()
        } else {
            d.u32()?
        };
        for _ in 0..count {
            let i = take(&mut d, version)?;
            let block = d.str()?;
            let below = (!block.is_empty()).then(|| block.to_owned());
            let payload = d.bytes()?;
            let mut r = Dec::new(payload);
            let plot = Plot::decode(&mut r)?;
            r.finish()?;
            let mut r = Dec::new(payload);
            if r.u8()? != 1 {
                return Err("未知田地版本".into());
            }
            let (crop, traits, _) = growth(&mut r, &s)?;
            let soil = Soil::decode(&mut d)?;
            if s.plots
                .insert(
                    i,
                    Bed {
                        crop,
                        traits,
                        plot,
                        soil,
                        below,
                    },
                )
                .is_some()
            {
                return Err("重复种植格".into());
            }
        }
        s.sticks.clear();
        let count = if version == 1 {
            d.u16()?.into()
        } else {
            d.u32()?
        };
        for _ in 0..count {
            let i = take(&mut d, version)?;
            s.empty(i)?;
            let t = d.u64()?;
            if t <= s.now {
                return Err("杂交时刻已过".into());
            }
            s.sticks.insert(i, t);
        }
        if version >= 2 {
            for _ in 0..d.u32()? {
                let pos = take(&mut d, version)?;
                let soil = Soil::decode(&mut d)?;
                if s.empty(pos).is_err() || s.tilled.insert(pos, soil).is_some() {
                    return Err("重复耕地".into());
                }
            }
        }
        s.house = Greenhouse::decode(&mut d)?;
        s.slots = s.inspect()?;
        s.stock = GhStock::decode(&mut d)?;
        for spot in &mut s.spots {
            *spot = RegenSpot::decode(&mut d)?;
        }
        s.outputs.clear();
        for _ in 0..d.u32()? {
            let id = d.str()?;
            let n = d.u64()?;
            if n == 0
                || n > u64::MAX / 2
                || !(id == "base:fiber" || s.crops.defs.iter().any(|c| c.produce == id))
                || s.outputs.insert(id.into(), n).is_some()
            {
                return Err("收获仓存档非法".into());
            }
        }
        s.seeds.clear();
        if version >= 3 {
            for _ in 0..d.u32()? {
                let k = (d.u16()?, d.u8()?, d.u8()?, d.u8()?);
                let n = d.u64()?;
                let max = mw_crops::TRAIT_MAX;
                if n == 0
                    || n > u64::MAX / 2
                    || usize::from(k.0) >= s.crops.defs.len()
                    || k.1.max(k.2).max(k.3) > max
                    || s.seeds.insert(k, n).is_some()
                {
                    return Err("种子库存档非法".into());
                }
            }
        }
        s.gh_modules = Default::default();
        if version >= 4 {
            s.gh_modules.growth = d.u8()?;
            s.gh_modules.harvest = match d.u8()? {
                0 => false,
                1 => true,
                _ => return Err("温室模块存档非法".into()),
            };
            if !s.gh_modules.fits(s.house.tier()) {
                return Err("温室模块存档非法".into());
            }
        }
        if version >= 5 {
            s.stock.warm_ml = d.u32()?;
        }
        d.finish()?;
        Ok(s)
    }
}
