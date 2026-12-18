use crate::{
    codec::{flag, version},
    vat::Batch,
    Colony, Vat,
};
use mw_genome::{Accum, Dec, Enc, ACC_UNIT};
use std::collections::BTreeMap;

impl Colony {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1)
            .u32(self.amount)
            .u64(self.at)
            .u8(u8::from(self.supplied))
            .u64(self.elapsed);
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let c = Self {
            amount: d.u32()?,
            at: d.u64()?,
            supplied: flag(d)?,
            elapsed: d.u64()?,
        };
        if c.elapsed >= c.period() {
            return Err("invalid colony clock".into());
        }
        Ok(c)
    }
}
fn read_items(d: &mut Dec) -> Result<Vec<(String, u32)>, String> {
    let mut items = Vec::new();
    for _ in 0..d.u32()? {
        items.push((d.str()?.to_owned(), d.u32()?));
    }
    Ok(items)
}
impl Vat {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1)
            .u64(self.at)
            .u8(u8::from(self.hand))
            .u8(self.target.unwrap_or(255))
            .u8(u8::from(self.strain.is_some()));
        if let Some(id) = &self.strain {
            e.str(id);
        }
        self.colony.encode(e);
        e.u8(u8::from(self.batch.is_some()));
        if let Some(b) = &self.batch {
            e.u64(b.remaining).u32(b.power);
            for list in [&b.outputs, &b.next] {
                e.u32(list.len() as u32);
                for (id, n) in list {
                    e.str(id).u32(*n);
                }
            }
        }
        e.u32(self.accs.len() as u32);
        for ((s, item), a) in &self.accs {
            e.str(s).str(item).u32(a.rem);
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let at = d.u64()?;
        let hand = flag(d)?;
        let target = match d.u8()? {
            255 => None,
            t @ 0..=4 => Some(t),
            _ => return Err("invalid target".into()),
        };
        let strain = if flag(d)? {
            Some(d.str()?.to_owned())
        } else {
            None
        };
        let colony = Colony::decode(d)?;
        if colony.at > at || strain.is_none() && colony.amount > 0 {
            return Err("inconsistent vat".into());
        }
        let batch = if flag(d)? {
            let b = Batch {
                remaining: d.u64()?,
                power: d.u32()?,
                outputs: read_items(d)?,
                next: read_items(d)?,
            };
            if b.remaining == 0
                || strain.is_none()
                || b.next.iter().any(|(_, r)| u64::from(*r) >= ACC_UNIT)
            {
                return Err("invalid vat batch".into());
            }
            Some(b)
        } else {
            None
        };
        let mut accs = BTreeMap::new();
        for _ in 0..d.u32()? {
            let key = (d.str()?.to_owned(), d.str()?.to_owned());
            let rem = d.u32()?;
            if u64::from(rem) >= ACC_UNIT || accs.insert(key, Accum { rem }).is_some() {
                return Err("invalid vat accumulator".into());
            }
        }
        Ok(Self {
            hand,
            strain,
            colony,
            target,
            batch,
            accs,
            at,
        })
    }
}
