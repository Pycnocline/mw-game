//! 催化熔炉的存档：按控制器位置记单元字节、已结算批数与没搬出的合金。读档后等结构成形接手。

use crate::catalyst::{CatalystSite, Kept};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 3;

impl CatalystSite {
    /// 全部熔炉的存档字节，含暂时没成形的。
    pub fn save(&self) -> Vec<u8> {
        let mut all = self.pending.clone();
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter() {
            let kept = Kept {
                unit: row.unit.snapshot(),
                settled: row.settled,
                owed: row.owed,
                smelt: row.smelt,
            };
            all.insert(pos, kept);
        }
        let mut out = vec![VERSION];
        out.extend((all.len() as u32).to_le_bytes());
        for (pos, kept) in all {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend(kept.settled.to_le_bytes());
            out.extend(kept.owed.to_le_bytes());
            out.push(kept.smelt);
            out.extend((kept.unit.len() as u32).to_le_bytes());
            out.extend(kept.unit);
        }
        out
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("催化熔炉存档为空")?;
        if version != VERSION {
            return Err("未知的催化熔炉存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("催化熔炉存档被截断".into());
            }
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("四字节"));
        let count = word(take(4)?);
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let mut v = [0i32; 3];
            for c in &mut v {
                *c = word(take(4)?) as i32;
            }
            let settled = word(take(4)?);
            let owed = word(take(4)?);
            let smelt = take(1)?[0];
            let len = word(take(4)?) as usize;
            let unit = take(len)?.to_vec();
            let kept = Kept {
                unit,
                settled,
                owed,
                smelt,
            };
            let pos = BlockPos::new(v[0], v[1], v[2]);
            if pending.insert(pos, kept).is_some() {
                return Err("催化熔炉存档里位置重复".into());
            }
        }
        if !rest.is_empty() {
            return Err("催化熔炉存档尾部多余".into());
        }
        // 已经在运转的炉直接换成存档状态，其余等结构成形。
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(kept) = pending.remove(pos) {
                if let Err(e) = row.unit.restore(&kept.unit) {
                    eprintln!("存档里 {pos:?} 的催化熔炉读不出：{e}");
                }
                (row.settled, row.owed, row.smelt) = (kept.settled, kept.owed, kept.smelt);
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
