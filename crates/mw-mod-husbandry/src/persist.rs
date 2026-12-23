//! 规则库负责蜂群遗传记录和设备内部余量，底座附加输入、收集仓和下一次喂养时刻。
use crate::HusbandrySystem;
use mw_genome::{read_genome, write_genome, Dec, Enc, RewriteLog};
use mw_husbandry::{Hive, Pen, Pod, Trough};

fn flag(d: &mut Dec<'_>) -> Result<bool, String> {
    match d.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("布尔值错误".into()),
    }
}
fn wr_opt(e: &mut Enc, v: Option<u64>) {
    e.u8(u8::from(v.is_some()));
    if let Some(t) = v {
        e.u64(t);
    }
}
fn rd_opt(d: &mut Dec<'_>) -> Result<Option<u64>, String> {
    match d.u8()? {
        0 => Ok(None),
        1 => Ok(Some(d.u64()?)),
        _ => Err("畜牧可选时间戳标记错误".into()),
    }
}
impl crate::Livestock {
    /// 写入 v7 个体状态段。
    pub fn encode(&self, e: &mut Enc) {
        e.u32(self.records.len() as u32);
        for (&id, r) in &self.records {
            e.u64(id);
            wr_opt(e, r.juvenile_until_ms);
            wr_opt(e, r.love_until_ms);
            e.u64(r.breed_cooldown_ms)
                .u64(r.milk_cooldown_ms)
                .u64(r.shear_cooldown_ms);
            wr_opt(e, r.next_egg_ms);
        }
    }
    /// 读取 v7 个体状态段。
    pub fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let mut records = std::collections::BTreeMap::new();
        for _ in 0..d.u32()? {
            let id = d.u64()?;
            let rec = crate::AnimalRecord {
                juvenile_until_ms: rd_opt(d)?,
                love_until_ms: rd_opt(d)?,
                breed_cooldown_ms: d.u64()?,
                milk_cooldown_ms: d.u64()?,
                shear_cooldown_ms: d.u64()?,
                next_egg_ms: rd_opt(d)?,
            };
            if records.insert(id, rec).is_some() {
                return Err(format!("重复的牲畜记录编号 {id}"));
            }
        }
        Ok(Self { records })
    }
}
impl HusbandrySystem {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u64(self.now)
            .u32(self.capacity)
            .u32(self.free)
            .u32(self.power)
            .u32(self.medium)
            .u64(self.progress)
            .u64(self.energy)
            .u8(self.hive_stalled.into())
            .u8(self.pod_stalled.into());
        self.house.encode(&mut e);
        e.u32(self.offspring.len() as u32);
        for (female, g) in &self.offspring {
            e.u8((*female).into());
            write_genome(&mut e, &self.rules.bees.schema, g);
        }
        e.str(self.adult.map_or("", |i| self.rules.animals[i].id.as_str()))
            .u64(self.next_pen.unwrap_or(0));
        self.pen.encode(&mut e);
        self.trough.encode(&mut e);
        self.pod.encode(&mut e);
        e.u32(self.outputs.len() as u32);
        for (id, n) in &self.outputs {
            e.str(id).u32(*n);
        }
        self.pasture.encode(&mut e);
        self.site.encode(&mut e);
        self.apiary.encode(&mut e);
        e.u32(self.apiary.offspring.len() as u32);
        for (female, g) in &self.apiary.offspring {
            e.u8((*female).into());
            write_genome(&mut e, &self.rules.bees.schema, g);
        }
        self.frames.encode(&mut e);
        self.herds.encode(&mut e);
        self.pasture.livestock.encode(&mut e);
        e.finish()
    }
    pub(super) fn decode(&self, b: &[u8], v: u32) -> Result<Self, String> {
        let mut d = Dec::new(b);
        let mut s = self.clone();
        s.now = d.u64()?;
        s.capacity = d.u32()?;
        s.free = d.u32()?;
        s.power = d.u32()?;
        s.medium = d.u32()?;
        s.progress = d.u64()?;
        s.energy = d.u64()?;
        s.hive_stalled = flag(&mut d)?;
        s.pod_stalled = flag(&mut d)?;
        let rules = &s.rules.bees;
        let mut log = RewriteLog::default();
        let fb = rules.fallbacks();
        s.house = Hive::decode_for(&mut d, rules, &fb, &mut log)?;
        s.offspring.clear();
        for _ in 0..d.u32()? {
            let female = flag(&mut d)?;
            s.offspring
                .push((female, read_genome(&mut d, &rules.schema, &fb, &mut log)?));
        }
        let id = d.str()?;
        s.adult = if id.is_empty() {
            None
        } else {
            Some(
                s.rules
                    .animals
                    .iter()
                    .position(|a| a.id == id)
                    .ok_or("未知家畜")?,
            )
        };
        s.next_pen = Some(d.u64()?).filter(|&t| t != 0);
        s.pen = Pen::decode(&mut d)?;
        if s.pen.capacity() != 1
            || s.adult.is_some_and(|i| s.pen.adults(i as u16) != 1)
            || (s.adult.is_none() && s.pen.occupied() != 0)
            || s.next_pen.is_some_and(|t| t <= s.now || s.adult.is_none())
        {
            return Err("饲养栏状态错误".into());
        }
        s.trough = Trough::decode(&mut d)?;
        s.pod = Pod::decode(&mut d)?;
        s.outputs.clear();
        let mut used = u64::from(s.free) + s.offspring.len() as u64;
        for _ in 0..d.u32()? {
            let id = d.str()?;
            let n = d.u32()?;
            if n == 0 || !mw_runtime::valid_id(id) || s.outputs.insert(id.into(), n).is_some() {
                return Err("产物仓状态错误".into());
            }
            used += u64::from(n);
        }
        s.pasture = if v >= 2 {
            crate::Pasture::decode(&mut d)?
        } else {
            crate::Pasture::new()
        };
        s.site = if v >= 3 {
            crate::Site::decode(&mut d)?
        } else {
            crate::Site::default()
        };
        if v >= 4 {
            let rules = s.rules.bees.clone();
            s.apiary.decode_tail(&mut d, &rules)?;
            s.apiary.offspring.clear();
            for _ in 0..d.u32()? {
                let female = flag(&mut d)?;
                let g = read_genome(
                    &mut d,
                    &rules.schema,
                    &rules.fallbacks(),
                    &mut RewriteLog::default(),
                )?;
                s.apiary.offspring.push((female, g));
            }
        }
        if v >= 5 {
            s.frames = crate::Frames::decode(&mut d)?;
        }
        if v >= 6 {
            s.herds = crate::Herds::decode(&mut d)?;
        }
        s.pasture.livestock = if v >= 7 {
            crate::Livestock::decode(&mut d)?
        } else {
            crate::Livestock::default()
        };
        d.finish()?;
        used += s.apiary.offspring.len() as u64;
        if used > u64::from(s.capacity) || s.progress >= s.rules.pod.cycle_ms {
            return Err("预留或周期进度错误".into());
        }
        Ok(s)
    }
}
