//! 箱子内容的存档：一个域，位置加每格的物品。读不出的域保持读档前的样子。

use super::containers::{Containers, CHEST_SLOTS};
use mw_logistics::store::Chest;
use mw_logistics::Stack;
use mw_runtime::{load_all, save_all, Persist, StateStore};
use mw_world::BlockPos;

/// 版本 2 起每个箱子带自己的格数；版本 1 的箱子一律 27 格。
/// 版本 3 起每个箱子再带每格容量（抽屉柜的格容量不同于物品堆叠上限）。
const VERSION: u8 = 3;

struct Domain<'a>(&'a mut Containers);

fn encode(c: &Containers) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend_from_slice(&(c.chests().len() as u32).to_le_bytes());
    for (p, chest) in c.chests() {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        out.extend_from_slice(&(chest.slots().len() as u32).to_le_bytes());
        out.extend_from_slice(&chest.stack_limit().to_le_bytes());
        for slot in chest.slots() {
            let (item, count) = slot.map_or((0, 0), |s| (s.item, s.count));
            out.extend_from_slice(&item.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
        }
    }
    out
}

fn decode(bytes: &[u8], limit: u32) -> Result<Vec<(BlockPos, Chest)>, String> {
    let mut at = 0usize;
    let mut next = |n: usize| -> Result<&[u8], String> {
        let end = at + n;
        let part = bytes.get(at..end).ok_or("箱子存档被截断")?;
        at = end;
        Ok(part)
    };
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let version = next(1)?[0];
    if !(1..=VERSION).contains(&version) {
        return Err("箱子存档版本不认识".into());
    }
    let n = word(next(4)?);
    let mut out = Vec::new();
    for _ in 0..n {
        let pos = BlockPos::new(
            word(next(4)?) as i32,
            word(next(4)?) as i32,
            word(next(4)?) as i32,
        );
        let slots = if version == 1 {
            CHEST_SLOTS
        } else {
            word(next(4)?) as usize
        };
        if slots == 0 || slots > 1024 {
            return Err("箱子存档里的格数不合理".into());
        }
        let cap = if version >= 3 { word(next(4)?) } else { limit };
        if cap == 0 {
            return Err("箱子存档里的格容量不合理".into());
        }
        // 格容量与普通箱不同的就是抽屉柜（容量都不等于单品堆叠上限）。
        let mut chest = Chest::new(slots, cap).with_unique_kind(version >= 3 && cap != limit);
        for i in 0..slots {
            let (item, count) = (word(next(4)?), word(next(4)?));
            if count > 0 {
                chest.set_slot(i, Some(Stack { item, count }));
            }
        }
        out.push((pos, chest));
    }
    if at != bytes.len() {
        return Err("箱子存档末尾有多余的字节".into());
    }
    Ok(out)
}

impl Persist for Domain<'_> {
    fn domain(&self) -> &'static str {
        "chests"
    }

    fn save_state(&self) -> Vec<u8> {
        encode(self.0)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let chests = decode(bytes, self.0.limit())?;
        for (pos, chest) in chests {
            self.0.restore(pos, chest);
        }
        Ok(())
    }
}

impl Containers {
    /// 写进存储，返回没写成的域和原因。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let d = Domain(self);
        let mut failed = save_all(store, &[&d]);
        let t = super::tanks_save::Domain(&mut self.tanks);
        failed.extend(save_all(store, &[&t]));
        failed
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原。没存过就保持原样，读不出的记在返回值里。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut d = Domain(self);
        let mut failed = load_all(store, &mut [&mut d]);
        let mut t = super::tanks_save::Domain(&mut self.tanks);
        failed.extend(load_all(store, &mut [&mut t]));
        failed
    }
}
