use crate::{Pod, Trough};
use mw_genome::{Accum, Dec, Enc, ACC_UNIT};
use std::collections::BTreeMap;

pub(crate) fn version(d: &mut Dec) -> Result<(), String> {
    if d.u8()? != 1 {
        return Err("unknown husbandry record version".into());
    }
    Ok(())
}
pub(crate) fn flag(d: &mut Dec) -> Result<bool, String> {
    match d.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("invalid boolean".into()),
    }
}
fn opt(e: &mut Enc, s: &Option<String>) {
    e.u8(u8::from(s.is_some()));
    if let Some(id) = s {
        e.str(id);
    }
}
fn read_opt(d: &mut Dec) -> Result<Option<String>, String> {
    if flag(d)? {
        Ok(Some(d.str()?.into()))
    } else {
        Ok(None)
    }
}
pub(crate) fn write_accs(e: &mut Enc, accs: &BTreeMap<String, Accum>) {
    e.u32(accs.len() as u32);
    for (id, a) in accs {
        e.str(id).u32(a.rem);
    }
}
pub(crate) fn read_accs(d: &mut Dec) -> Result<BTreeMap<String, Accum>, String> {
    let mut out = BTreeMap::new();
    for _ in 0..d.u32()? {
        let id = d.str()?;
        let rem = d.u32()?;
        if u64::from(rem) >= ACC_UNIT || out.insert(id.to_owned(), Accum { rem }).is_some() {
            return Err(format!("invalid accumulator {id}"));
        }
    }
    Ok(out)
}
impl Pod {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1)
            .u64(self.at)
            .u64(self.progress)
            .u8(u8::from(self.running));
        opt(e, &self.archive);
        opt(e, &self.paid);
        write_accs(e, &self.accs);
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let at = d.u64()?;
        let progress = d.u64()?;
        let running = flag(d)?;
        let archive = read_opt(d)?;
        let paid = read_opt(d)?;
        if running && paid.is_none() || !running && progress != 0 || progress > at {
            return Err("inconsistent archive cycle".into());
        }
        Ok(Self {
            at,
            progress,
            running,
            archive,
            paid,
            accs: read_accs(d)?,
        })
    }
}
impl Trough {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u32(self.0.len() as u32);
        for (id, n) in &self.0 {
            e.str(id).u32(*n);
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let mut out = BTreeMap::new();
        for _ in 0..d.u32()? {
            if out.insert(d.str()?.to_owned(), d.u32()?).is_some() {
                return Err("duplicate feed".into());
            }
        }
        Ok(Self(out))
    }
}
