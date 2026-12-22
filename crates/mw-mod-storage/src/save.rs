//! 阵列的存档：按控制器位置记存量（毫单位）和充电来源，读档后放进待接手表，结构成形时接回。

use crate::site::StorageSite;
use mw_machine::Factory;
use mw_world::BlockPos;

const VERSION: u8 = 2;

impl StorageSite {
    /// 全部阵列的存档字节，含还没接回的待接手存量。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut all: std::collections::BTreeMap<BlockPos, u64> = self.pending.clone();
        for (&ctl, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                all.insert(ctl, factory.plant.grid().stored(i));
            }
        }
        let mut out = vec![VERSION];
        out.extend((all.len() as u32).to_le_bytes());
        for (pos, mu) in all {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend(mu.to_le_bytes());
            out.push(u8::from(self.charge_any.contains(&pos)));
        }
        out
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("储能存档为空")?;
        if version != VERSION {
            return Err("未知的储能存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("储能存档被截断".into());
            }
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let count = u32::from_le_bytes(take(4)?.try_into().expect("四字节"));
        let mut pending = std::collections::BTreeMap::new();
        let mut charge_any = std::collections::BTreeSet::new();
        for _ in 0..count {
            let mut v = [0i32; 3];
            for c in &mut v {
                *c = i32::from_le_bytes(take(4)?.try_into().expect("四字节"));
            }
            let mu = u64::from_le_bytes(take(8)?.try_into().expect("八字节"));
            let pos = BlockPos::new(v[0], v[1], v[2]);
            match take(1)? {
                [0] => {}
                [1] => {
                    charge_any.insert(pos);
                }
                _ => return Err("储能存档里充电来源不对".into()),
            }
            if pending.insert(pos, mu).is_some() {
                return Err("储能存档里控制器位置重复".into());
            }
        }
        if !rest.is_empty() {
            return Err("储能存档尾部多余".into());
        }
        self.pending = pending;
        self.charge_any = charge_any;
        Ok(())
    }
}
