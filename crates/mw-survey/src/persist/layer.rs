use super::{ordered, read_pos, write_pos, VERSION};
use crate::{Entry, Layer, Reading, SiteKey, SiteKind};
use mw_save::{Reader, Writer};

impl Layer {
    pub(super) fn write_to(&self, w: &mut Writer) {
        w.u32(self.entries.len() as u32);
        for (k, e) in &self.entries {
            w.u8(k.kind as u8);
            write_pos(w, k.pos);
            w.u8(e.level).u8(e.reading.is_some() as u8);
            if let Some(r) = e.reading {
                w.u32(r.remaining).u64(r.at_ms);
            }
        }
    }

    pub(super) fn read_from(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut layer = Self::default();
        let mut prev = None;
        for _ in 0..r.u32()? {
            let kind = match r.u8()? {
                0 => SiteKind::Deposit,
                1 => SiteKind::FluidField,
                2 => SiteKind::Ruin,
                _ => return Err("未知场地类型".into()),
            };
            let k = SiteKey {
                kind,
                pos: read_pos(r)?,
            };
            ordered(&mut prev, k)?;
            let level = r.u8()?;
            if level > 3 {
                return Err("勘测等级无效".into());
            }
            let reading = match r.u8()? {
                0 => None,
                1 if level == 3 => {
                    let remaining = r.u32()?;
                    if kind == SiteKind::FluidField && remaining > 1000 {
                        return Err("储量比例超出千分比范围".into());
                    }
                    Some(Reading {
                        remaining,
                        at_ms: r.u64()?,
                    })
                }
                _ => return Err("读数与勘测等级不匹配".into()),
            };
            layer.entries.insert(k, Entry { level, reading });
        }
        Ok(layer)
    }

    /// 制卷时间单独存放，不覆盖各场地的原始读数时刻。
    pub fn to_scroll(&self, at_ms: u64) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u64(at_ms);
        self.write_to(&mut w);
        w.finish()
    }

    pub fn read_scroll(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "勘测卷截断")? != VERSION {
            return Err("未知勘测卷版本");
        }
        let _at_ms = r.u64().map_err(|_| "缺少制卷时间")?;
        let layer = Self::read_from(&mut r).map_err(|_| "勘测卷条目无效")?;
        if !r.is_empty() {
            return Err("勘测卷尾部有多余数据");
        }
        self.merge(&layer);
        Ok(())
    }
}
