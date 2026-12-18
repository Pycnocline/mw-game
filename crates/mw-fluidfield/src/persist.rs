//! 储量存档：每块被抽过的田一条，随 `mw-save` 的状态存档。

use crate::field::FieldId;
use crate::ledger::{Ledger, State};
use mw_save::{Persist, Reader, Writer};

/// 状态存档的域名。
pub const DOMAIN: &str = "fluid-fields";
const VERSION: u8 = 1;

/// 把 [`Ledger`] 接到 `mw-save`。
pub struct LedgerSave<'a>(pub &'a mut Ledger);

impl Ledger {
    /// 将全部被记录的流体田状态编码为确定性小端字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.fields.len() as u32);
        for (id, s) in &self.fields {
            w.u64(id.x as u64).u64(id.z as u64);
            w.u32(s.reserve).u64(s.idle_ms).u32(s.frac).u32(s.r0);
        }
        w.finish()
    }

    /// 从 [`Ledger::to_bytes`] 产生的字节解码并构造新账本，校验失败不返回部分状态。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("流体田存档版本不认识".into());
        }
        let mut fields = std::collections::BTreeMap::new();
        for _ in 0..r.u32()? {
            let id = FieldId {
                x: r.u64()? as i64,
                z: r.u64()? as i64,
            };
            let s = State {
                reserve: r.u32()?,
                idle_ms: r.u64()?,
                frac: r.u32()?,
                r0: r.u32()?,
            };
            if s.r0 == 0
                || s.reserve > s.r0
                || s.frac >= 100
                || s.idle_ms >= crate::field::RECOVER_MS
            {
                return Err("流体田存档里有不合理的数值".into());
            }
            fields.insert(id, s);
        }
        if !r.is_empty() {
            return Err("流体田存档末尾有多余字节".into());
        }
        Ok(Self { fields })
    }
}

impl Persist for LedgerSave<'_> {
    fn domain(&self) -> &'static str {
        DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.to_bytes()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        *self.0 = Ledger::from_bytes(bytes)?;
        Ok(())
    }
}
