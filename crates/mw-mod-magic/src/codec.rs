//! 底座保存完整成分、投入缺口与绝对交期。恢复时验证容量、非负消耗与待领数量。
use crate::pot::{Brew, MagicSnapshot, Ritual};
use mw_magic::{cauldron, Spectrum};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;
fn write(w: &mut Writer, s: Spectrum) {
    for n in s.0 {
        w.u32(n);
    }
}
fn read(r: &mut Reader<'_>) -> Result<Spectrum, String> {
    let mut s = Spectrum::default();
    let mut total = 0u32;
    for n in &mut s.0 {
        *n = r.u32()?;
        total = total.checked_add(*n).ok_or("成分总数越界")?;
    }
    Ok(s)
}
fn recipe(r: &mut Reader<'_>) -> Result<String, String> {
    let name = r.str()?;
    if !mw_runtime::valid_id(name) {
        return Err("无效配方标识".into());
    }
    Ok(name.to_owned())
}
impl MagicSnapshot {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, self.held);
        w.u64(self.brew.as_ref().map_or(0, |b| b.at_ms));
        if let Some(b) = &self.brew {
            write(&mut w, b.item);
        }
        w.u32(u32::from(self.ritual.is_some()));
        if let Some(r) = &self.ritual {
            w.str(&r.recipe)
                .u64(r.duration_ms)
                .u64(r.at_ms.unwrap_or(0));
            write(&mut w, r.need);
            write(&mut w, r.missing);
        }
        w.u32(self.ready.len() as u32);
        for (recipe, n) in &self.ready {
            w.str(recipe).u64(*n);
        }
        w.finish()
    }
    pub(super) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let held = read(&mut r)?;
        cauldron(&held, &Spectrum::default()).map_err(|_| "锅容量异常")?;
        let brew = match r.u64()? {
            0 => None,
            at_ms => {
                let item = read(&mut r)?;
                if item.is_empty() || cauldron(&held, &item).is_err() {
                    return Err("无效的在制投入".into());
                }
                Some(Brew { item, at_ms })
            }
        };
        let ritual = match r.u32()? {
            0 => None,
            1 => {
                let recipe = recipe(&mut r)?;
                let duration_ms = r.u64()?;
                let due = r.u64()?;
                let need = read(&mut r)?;
                let missing = read(&mut r)?;
                if need.is_empty()
                    || duration_ms == 0
                    || missing.is_empty() != (due > 0)
                    || missing.iter().any(|(e, n)| n > need[e] || held[e] != 0)
                {
                    return Err("仪式的消耗或进度异常".into());
                }
                Some(Ritual {
                    recipe,
                    duration_ms,
                    need,
                    missing,
                    at_ms: (due != 0).then_some(due),
                })
            }
            _ => return Err("无效仪式标志".into()),
        };
        let mut ready = BTreeMap::new();
        for _ in 0..r.u32()? {
            let recipe = recipe(&mut r)?;
            let n = r.u64()?;
            if n == 0 || n == u64::MAX || ready.insert(recipe, n).is_some() {
                return Err("无效仪式产出".into());
            }
        }
        if !r.is_empty() {
            return Err("仪式存档尾部多余".into());
        }
        Ok(Self {
            held,
            brew,
            ritual,
            ready,
        })
    }
}
