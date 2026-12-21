//! 存档：按控制器位置记水库账与两侧缓冲（缓冲里的电并进进出账，读回后重新建端子）。

use super::row::Row;
use super::site::PumpedSite;
use mw_gridstore::Station;
use mw_machine::Factory;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl PumpedSite {
    /// 全部站的存档字节。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let rows = self.rows.0.read().unwrap_or_else(|e| e.into_inner());
        let grid = factory.plant.grid();
        let mut out = vec![VERSION];
        out.extend((rows.len() as u32).to_le_bytes());
        for (pos, row) in rows.iter() {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            let inbox: u64 = row.pumps.iter().map(|o| grid.stored(o.index)).sum();
            let outbox: u64 = row.turbines.iter().map(|o| grid.fuel(o.index)).sum();
            for v in [
                row.water,
                u64::from(row.head),
                row.inbox + inbox,
                row.outbox + outbox,
            ] {
                out.extend(v.to_le_bytes());
            }
            let station = row.station.encode();
            out.extend((station.len() as u32).to_le_bytes());
            out.extend(station);
        }
        out
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("抽水蓄能存档为空")?;
        if version != VERSION {
            return Err("未知的抽水蓄能存档版本".into());
        }
        let mut take = |n: usize| -> Result<&[u8], String> {
            let (head, tail) = rest.split_at_checked(n).ok_or("抽水蓄能存档被截断")?;
            rest = tail;
            Ok(head)
        };
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("四字节"));
        let long = |b: &[u8]| u64::from_le_bytes(b.try_into().expect("八字节"));
        let mut loaded = BTreeMap::new();
        for _ in 0..word(take(4)?) {
            let mut v = [0i32; 3];
            for c in &mut v {
                *c = word(take(4)?) as i32;
            }
            let water = long(take(8)?);
            let head = u32::try_from(long(take(8)?)).map_err(|_| "抽水蓄能水头越界")?;
            let mut row = Row::new(water, head);
            row.inbox = long(take(8)?);
            row.outbox = long(take(8)?);
            let len = word(take(4)?) as usize;
            row.station =
                Station::decode(take(len)?).map_err(|_| "抽水蓄能水库账读不出".to_string())?;
            if loaded
                .insert(BlockPos::new(v[0], v[1], v[2]), row)
                .is_some()
            {
                return Err("抽水蓄能存档里控制器位置重复".into());
            }
        }
        if !rest.is_empty() {
            return Err("抽水蓄能存档尾部多余".into());
        }
        *self.rows.0.write().unwrap_or_else(|e| e.into_inner()) = loaded;
        Ok(())
    }
}
