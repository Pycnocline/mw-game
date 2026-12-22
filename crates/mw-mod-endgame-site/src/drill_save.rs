//! 批量钻机的存档：按方块位置记累计产量、余数与未搬走的矿石。

use crate::drill::DrillSite;
use mw_machine::Factory;
use mw_oredist::bulk_drill::BulkDrill;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

/// 单台的字节：产量、余数、各成分持有量。
fn encode(drill: &BulkDrill, held: &[u64]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [drill.produced(), drill.carry_milli()]
        .into_iter()
        .chain(held.iter().copied())
    {
        out.extend(v.to_le_bytes());
    }
    out
}

/// [`encode`] 的逆；成分数对不上或数值非法返回 `None`。
pub(crate) fn decode(tier: u8, weights: &[u32], bytes: &[u8]) -> Option<(BulkDrill, Vec<u64>)> {
    if bytes.len() != (2 + weights.len()) * 8 {
        return None;
    }
    let mut values = bytes
        .chunks_exact(8)
        .map(|c| u64::from_le_bytes(c.try_into().expect("八字节")));
    let (produced, carry) = (values.next()?, values.next()?);
    let drill = BulkDrill::restore(tier, weights, produced, carry)?;
    Some((drill, values.collect()))
}

impl DrillSite {
    /// 全部钻机的存档字节，含还没被方块认领的。单元先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let now = factory.plant.now_ms();
        let mut all: BTreeMap<BlockPos, Vec<u8>> = self.pending.clone();
        for (&pos, row) in self.units.rows().iter() {
            let mut at = row.clone();
            at.advance_to(now);
            all.insert(pos, encode(&at.drill, &at.held));
        }
        let mut out = vec![VERSION];
        out.extend((all.len() as u32).to_le_bytes());
        for (pos, bytes) in all {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        out
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("批量钻机存档为空")?;
        if version != VERSION {
            return Err("未知的批量钻机存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("批量钻机存档被截断".into());
            }
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let count = u32::from_le_bytes(take(4)?.try_into().expect("四字节"));
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let mut v = [0i32; 3];
            for c in &mut v {
                *c = i32::from_le_bytes(take(4)?.try_into().expect("四字节"));
            }
            let len = u32::from_le_bytes(take(4)?.try_into().expect("四字节")) as usize;
            pending.insert(BlockPos::new(v[0], v[1], v[2]), take(len)?.to_vec());
        }
        if !rest.is_empty() {
            return Err("批量钻机存档尾部多余".into());
        }
        // 已经在运转的换成存档状态；其余等方块来认领。
        for (pos, row) in self.units.rows().iter_mut() {
            if let Some(b) = pending.remove(pos) {
                match decode(row.tier, &row.weights, &b) {
                    Some((d, h)) => (row.drill, row.held) = (d, h),
                    None => eprintln!("存档里 {pos:?} 的批量钻机读不出"),
                }
            }
        }
        self.pending = pending;
        Ok(())
    }
}
