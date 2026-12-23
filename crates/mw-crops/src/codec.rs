use crate::{
    greenhouse::Slot,
    growth::{Growth, Phase},
    Block, GhBlock, Greenhouse, Plot, Soil, Traits,
};
use mw_genome::{Accum, Dec, Enc, EnvMiss, ACC_UNIT};

pub(crate) fn version(d: &mut Dec) -> Result<(), String> {
    if d.u8()? != 1 {
        return Err("unknown crop record version".into());
    }
    Ok(())
}
fn write_growth(g: &Growth, e: &mut Enc) {
    let phase = match g.phase {
        Phase::Start => 0,
        Phase::Growing => 1,
        Phase::Ripe => 2,
        Phase::Beyond => 3,
    };
    e.u16(g.crop)
        .u8(g.traits.growth)
        .u8(g.traits.fruit)
        .u8(g.traits.resist)
        .u8(g.stage)
        .u64(g.at)
        .u8(phase)
        .u32(g.acc.rem);
}
fn read_growth(d: &mut Dec) -> Result<Growth, String> {
    let crop = d.u16()?;
    let traits = Traits {
        growth: d.u8()?,
        fruit: d.u8()?,
        resist: d.u8()?,
    };
    let stage = d.u8()?;
    let at = d.u64()?;
    let phase = match d.u8()? {
        0 => Phase::Start,
        1 => Phase::Growing,
        2 => Phase::Ripe,
        3 if at == u64::MAX => Phase::Beyond,
        _ => return Err("invalid crop phase".into()),
    };
    let acc = Accum { rem: d.u32()? };
    if crop > 255 || stage == 0 || !traits.valid() || u64::from(acc.rem) >= ACC_UNIT {
        return Err("invalid crop state".into());
    }
    Ok(Growth {
        crop,
        traits,
        stage,
        at,
        phase,
        acc,
    })
}
fn misses(e: &mut Enc, v: &[EnvMiss]) {
    e.u8(v.len() as u8);
    for &m in v {
        let (code, n) = match m {
            EnvMiss::TempLow(n) => (0, n),
            EnvMiss::TempHigh(n) => (1, n),
            EnvMiss::HumidLow(n) => (2, n),
            EnvMiss::HumidHigh(n) => (3, n),
        };
        e.u8(code).u8(n);
    }
}
fn read_misses(d: &mut Dec) -> Result<Vec<EnvMiss>, String> {
    let len = d.u8()?;
    if !(1..=2).contains(&len) {
        return Err("invalid climate count".into());
    }
    let mut out = Vec::new();
    for _ in 0..len {
        let (code, n) = (d.u8()?, d.u8()?);
        out.push(match code {
            0 => EnvMiss::TempLow(n),
            1 => EnvMiss::TempHigh(n),
            2 => EnvMiss::HumidLow(n),
            3 => EnvMiss::HumidHigh(n),
            _ => return Err("invalid climate code".into()),
        });
    }
    Ok(out)
}

impl Soil {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u32(self.nutrient);
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let nutrient = d.u32()?;
        if nutrient > 100 {
            return Err("soil overflow".into());
        }
        Ok(Self { nutrient })
    }
}

impl Plot {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1);
        write_growth(&self.growth, e);
        match &self.blocked {
            None => {
                e.u8(0);
            }
            Some(Block::Substrate(id)) => {
                e.u8(1).str(id);
            }
            Some(Block::Climate(v)) => misses(e.u8(2), v),
            Some(Block::Dry) => {
                e.u8(3);
            }
            Some(Block::Nutrient { need, have }) => {
                e.u8(4).u32(*need).u32(*have);
            }
            Some(Block::Dark) => {
                e.u8(5);
            }
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let growth = read_growth(d)?;
        let blocked = match d.u8()? {
            0 => None,
            1 => Some(Block::Substrate(d.str()?.into())),
            2 => Some(Block::Climate(read_misses(d)?)),
            3 => Some(Block::Dry),
            4 => Some(Block::Nutrient {
                need: d.u32()?,
                have: d.u32()?,
            }),
            5 => Some(Block::Dark),
            _ => return Err("invalid plot block".into()),
        };
        if blocked.is_some() && growth.phase != Phase::Start {
            return Err("inconsistent plot".into());
        }
        Ok(Self { growth, blocked })
    }
}

fn write_block(e: &mut Enc, block: &Option<GhBlock>) {
    match block {
        None => {
            e.u8(0);
        }
        Some(GhBlock::Substrate(id)) => {
            e.u8(1).str(id);
        }
        Some(GhBlock::Climate(v)) => misses(e.u8(2), v),
        Some(GhBlock::Water { missing }) => {
            e.u8(3).u32(*missing);
        }
        Some(GhBlock::Nutrient { need, have }) => {
            e.u8(4).u32(*need).u32(*have);
        }
        Some(GhBlock::Output(v)) => {
            e.u8(5).u32(v.len() as u32);
            for (id, n) in v {
                e.str(id).u32(*n);
            }
        }
    }
}
fn read_block(d: &mut Dec) -> Result<Option<GhBlock>, String> {
    Ok(Some(match d.u8()? {
        0 => return Ok(None),
        1 => GhBlock::Substrate(d.str()?.into()),
        2 => GhBlock::Climate(read_misses(d)?),
        3 => GhBlock::Water { missing: d.u32()? },
        4 => GhBlock::Nutrient {
            need: d.u32()?,
            have: d.u32()?,
        },
        5 => {
            let mut v = Vec::new();
            for _ in 0..d.u32()? {
                v.push((d.str()?.into(), d.u32()?));
            }
            GhBlock::Output(v)
        }
        _ => return Err("invalid greenhouse block".into()),
    }))
}

impl Greenhouse {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1)
            .u8(self.tier)
            .u8(self.shift.0 as u8)
            .u8(self.shift.1 as u8)
            .u32(self.pool);
        for s in &self.slots {
            let Some(slot) = s else {
                e.u8(0);
                continue;
            };
            e.u8(slot.count);
            write_growth(&slot.growth, e);
            if let Some(id) = &slot.substrate {
                e.u8(1).str(id);
            } else {
                e.u8(0);
            }
            write_block(e, &slot.blocked);
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let tier = d.u8()?;
        if !matches!(tier, 3 | 4) {
            return Err("invalid tier".into());
        }
        let mut g = Self::new(tier);
        g.set_shift(d.u8()? as i8, d.u8()? as i8)?;
        g.pool = d.u32()?;
        if g.pool >= 100 {
            return Err("invalid nutrient pool".into());
        }
        for s in &mut g.slots {
            let count = d.u8()?;
            if count == 0 {
                continue;
            }
            if count > 64 {
                return Err("invalid plant count".into());
            }
            let growth = read_growth(d)?;
            let substrate = match d.u8()? {
                0 => None,
                1 => Some(d.str()?.into()),
                _ => return Err("invalid substrate flag".into()),
            };
            let blocked = read_block(d)?;
            let valid = match &blocked {
                Some(GhBlock::Output(_)) => growth.phase == Phase::Ripe,
                Some(_) => growth.phase == Phase::Start,
                None => growth.phase != Phase::Ripe,
            };
            if !valid {
                return Err("inconsistent slot".into());
            }
            *s = Some(Slot {
                count,
                growth,
                substrate,
                blocked,
            });
        }
        Ok(g)
    }
}

impl crate::GhStock {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u32(self.fertilizer).u32(self.water_micro);
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        Ok(Self {
            fertilizer: d.u32()?,
            water_micro: d.u32()?,
            // 温水由宿主另存，这份布局不含它。
            warm_ml: 0,
        })
    }
}
