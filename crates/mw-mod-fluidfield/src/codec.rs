//! 读入旧储量域，新增井口余量和冷却截止时间。完整检查后才替换旧状态。

use crate::{Field, FieldId, FluidDrawn, Ledger, Tap, Wells, CYCLE_MS};
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const FORMAT: u8 = 2;

impl Wells {
    /// 同一份编码用于工厂存档和底座域。名称映射由工厂重建。
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.now)
            .u64(self.total_drawn_ml)
            .bytes(&self.ledger.to_bytes())
            .u32(self.fields.len() as u32);
        for f in self.fields.values() {
            w.u64(f.id.x as u64)
                .u64(f.id.z as u64)
                .str(&f.fluid)
                .u32(f.reserve)
                .u32(f.rate);
        }
        w.u32(self.queued.len() as u32);
        for ev in &self.queued {
            w.u64(ev.field.x as u64)
                .u64(ev.field.z as u64)
                .u32(ev.amount)
                .u32(ev.reserve);
        }
        w.u8(FORMAT)
            .u64(self.map.seed as u64)
            .u32(self.taps.len() as u32);
        for (p, t) in &self.taps {
            w.i32(p.x).i32(p.y).i32(p.z).u32(t.owed).u64(t.ready_at);
        }
        w.finish()
    }

    /// 旧版域只有储量，首次读入时从空井口开始。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        if let Ok(ledger) = Ledger::from_bytes(bytes) {
            let mut fresh = Self::new(self.map.seed, self.names.clone());
            fresh.ledger = ledger;
            *self = fresh;
            return Ok(());
        }
        *self = self.decode(bytes)?;
        Ok(())
    }

    pub(super) fn decode(&self, bytes: &[u8]) -> Result<Self, String> {
        let mut next = Self::new(self.map.seed, self.names.clone());
        let mut r = Reader::new(bytes);
        let now_ms = r.u64()?;
        let total_drawn_ml = r.u64()?;
        let ledger = Ledger::from_bytes(r.bytes()?)?;
        let f_len = r.u32()? as usize;
        let mut fields = BTreeMap::new();
        for _ in 0..f_len {
            let id = FieldId {
                x: r.u64()? as i64,
                z: r.u64()? as i64,
            };
            let fluid = r.str()?.to_string();
            let reserve = r.u32()?;
            let rate = r.u32()?;
            if fields.contains_key(&id) || fluid.is_empty() || rate < 5 || reserve < rate {
                return Err("流体田存档条目非法".into());
            }
            fields.insert(
                id,
                Field {
                    id,
                    fluid,
                    reserve,
                    rate,
                },
            );
        }
        let q_len = r.u32()? as usize;
        let mut queued = Vec::with_capacity(q_len.min(256));
        for _ in 0..q_len {
            let field = FieldId {
                x: r.u64()? as i64,
                z: r.u64()? as i64,
            };
            let amount = r.u32()?;
            let reserve = r.u32()?;
            queued.push(FluidDrawn {
                field,
                amount,
                reserve,
            });
        }
        next.now = now_ms;
        next.total_drawn_ml = total_drawn_ml;
        next.fields = fields;
        next.ledger = ledger;
        next.queued = queued;
        if r.is_empty() {
            return Ok(next);
        }
        if r.u8()? != FORMAT || r.u64()? as i64 != self.map.seed {
            return Err("流体田版本或种子不一致".into());
        }
        for _ in 0..r.u32()? {
            let pos = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            let field = next.field_at(pos).ok_or("井口下没有流体田")?;
            let tap = Tap {
                owed: r.u32()?,
                ready_at: r.u64()?,
            };
            if next.fields.contains_key(&field.id)
                || tap.owed > field.rate
                || tap.ready_at < CYCLE_MS
                || tap.ready_at - CYCLE_MS > next.now
                || next.taps.insert(pos, tap).is_some()
            {
                return Err("井口位置、余量或冷却时间无效".into());
            }
        }
        if !r.is_empty() {
            return Err("井口存档有多余数据".into());
        }
        Ok(next)
    }
}
