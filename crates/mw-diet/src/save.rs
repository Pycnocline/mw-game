use crate::{
    codec::*, Cabinet, DietRules, Hunger, Intensity, Kitchen, Nutrients, Pos, Variety,
    EXHAUSTION_STEP, MAX_FOOD, MILLI,
};
use std::collections::BTreeSet;

impl Hunger {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![2, self.bar];
        put(&mut b, self.saturation);
        put(&mut b, self.exhaustion);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let (ver, mut d) = Reader::versioned(b)?;
        match ver {
            1 => {
                let bar = d.byte()?;
                let acc_ms = d.num()?;
                if bar > MAX_FOOD || acc_ms >= 240_000 {
                    return Err("invalid hunger".into());
                }
                d.finish(Self::with_bar(bar))
            }
            2 => {
                let bar = d.byte()?;
                let saturation = d.num()?;
                let exhaustion = d.num()?;
                if bar > MAX_FOOD
                    || saturation > u32::from(bar) * MILLI
                    || exhaustion >= EXHAUSTION_STEP
                {
                    return Err("invalid hunger".into());
                }
                d.finish(Self {
                    bar,
                    saturation,
                    exhaustion,
                })
            }
            _ => Err("unknown diet version".into()),
        }
    }
}
impl Nutrients {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.vals);
        put(&mut b, self.acc_ms);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let mut vals = [0; 4];
        vals.copy_from_slice(d.take(4)?);
        let acc_ms = d.num()?;
        if vals.iter().any(|&v| v > 100) || acc_ms >= 120000 {
            return Err("invalid nutrition".into());
        }
        d.finish(Self { vals, acc_ms })
    }
}
impl Variety {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.0.len() as u8];
        for key in &self.0 {
            text(&mut b, key);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let n = d.byte()?;
        if n > 12 {
            return Err("too many meals".into());
        }
        let mut v = Self::default();
        for _ in 0..n {
            v.0.push_back(d.text()?);
        }
        d.finish(v)
    }
}
impl Intensity {
    pub fn encode(&self) -> Vec<u8> {
        vec![
            1,
            match self {
                Self::Relaxed => 0,
                Self::Standard => 1,
                Self::Strict => 2,
            },
        ]
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let v = match d.byte()? {
            0 => Self::Relaxed,
            1 => Self::Standard,
            2 => Self::Strict,
            _ => return Err("invalid intensity".into()),
        };
        d.finish(v)
    }
}
impl DietRules {
    pub fn encode(&self) -> Vec<u8> {
        vec![1, u8::from(self.nutrients), u8::from(self.variety)]
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let v = Self {
            nutrients: d.flag()?,
            variety: d.flag()?,
        };
        d.finish(v)
    }
}
impl Kitchen {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        put(&mut b, self.water_micro);
        put(&mut b, self.processes.len() as u32);
        for id in &self.processes {
            text(&mut b, id);
        }
        put(&mut b, self.cabinets.len() as u32);
        for c in &self.cabinets {
            for x in [c.pos.x, c.pos.y, c.pos.z] {
                put(&mut b, x as u32);
            }
            put(&mut b, c.dist);
            b.push(u8::from(c.reserved));
            put(&mut b, c.slots.len() as u32);
            for slot in &c.slots {
                b.push(u8::from(slot.is_some()));
                if let Some((id, n)) = slot {
                    text(&mut b, id);
                    put(&mut b, *n);
                }
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let mut k = Self {
            water_micro: d.num()?,
            ..Self::default()
        };
        for _ in 0..d.num()? {
            if !k.processes.insert(d.text()?) {
                return Err("duplicate process".into());
            }
        }
        let count = d.num()?;
        if count > 32 {
            return Err("too many cabinets".into());
        }
        let mut seen = BTreeSet::new();
        for _ in 0..count {
            let pos = Pos {
                x: d.num()? as i32,
                y: d.num()? as i32,
                z: d.num()? as i32,
            };
            if !seen.insert(pos) {
                return Err("duplicate cabinet".into());
            }
            let dist = d.num()?;
            let reserved = d.flag()?;
            let n = d.num()?;
            if n > 18 {
                return Err("too many cabinet slots".into());
            }
            let mut slots = Vec::new();
            for _ in 0..n {
                slots.push(if d.flag()? {
                    Some((d.text()?, d.num()?))
                } else {
                    None
                });
            }
            k.cabinets.push(Cabinet {
                pos,
                dist,
                reserved,
                slots,
            });
        }
        d.finish(k)
    }
}
