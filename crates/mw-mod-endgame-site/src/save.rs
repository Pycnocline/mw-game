//! 收集器的存档：按方块位置记单元字节。读档后放进待认领表，方块出现时接手。

use crate::site::EndgameSite;
use mw_machine::Factory;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl EndgameSite {
    /// 全部收集器的存档字节，含还没被方块认领的待接手状态。单元先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let now = factory.plant.now_ms();
        let mut all: BTreeMap<BlockPos, Vec<u8>> = self.pending.clone();
        let rows = self.units.rows.read().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter() {
            all.insert(pos, row.unit.snapshot_at(now));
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
        let (&version, mut rest) = bytes.split_first().ok_or("终局设备存档为空")?;
        if version != VERSION {
            return Err("未知的终局设备存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("终局设备存档被截断".into());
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
            let body = take(len)?.to_vec();
            if pending
                .insert(BlockPos::new(v[0], v[1], v[2]), body)
                .is_some()
            {
                return Err("终局设备存档里位置重复".into());
            }
        }
        if !rest.is_empty() {
            return Err("终局设备存档尾部多余".into());
        }
        // 已经在运转的单元直接换成存档状态；其余等方块来认领。
        let mut rows = self.units.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(b) = pending.remove(pos) {
                if let Err(e) = row.unit.restore(&b) {
                    eprintln!("存档里 {pos:?} 的微粒收集器读不出：{e}");
                }
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
