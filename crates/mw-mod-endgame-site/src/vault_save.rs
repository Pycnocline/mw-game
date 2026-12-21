//! 储能塔的存档：按核心位置记存量（毫单位），读档后放进待接手表，结构成形时接回。
//! 层数不存，由结构现场数出来。

use crate::vault::VaultSite;
use mw_machine::Factory;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl VaultSite {
    /// 全部塔的存档字节，含还没接回与停止中的待接手存量。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut all: BTreeMap<BlockPos, u64> = self.pending.clone();
        for (&core, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                all.insert(core, factory.plant.grid().stored(i));
            }
        }
        let mut out = vec![VERSION];
        out.extend((all.len() as u32).to_le_bytes());
        for (pos, mu) in all {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend(mu.to_le_bytes());
        }
        out
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("储能塔存档为空")?;
        if version != VERSION {
            return Err("未知的储能塔存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("储能塔存档被截断".into());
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
            let mu = u64::from_le_bytes(take(8)?.try_into().expect("八字节"));
            if pending
                .insert(BlockPos::new(v[0], v[1], v[2]), mu)
                .is_some()
            {
                return Err("储能塔存档里核心位置重复".into());
            }
        }
        if !rest.is_empty() {
            return Err("储能塔存档尾部多余".into());
        }
        self.pending = pending;
        Ok(())
    }
}
