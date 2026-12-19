//! 底座箱子的 `"chests"` 存档域编解码，与原有 v1/v2 二进制布局逐字节兼容。

use crate::chests::{Chest, ChestStack, Chests, CHEST_SLOTS};
use crate::saving::Saving;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_world::{BlockPos, BlockRegistry};

const VERSION: u8 = 2;

struct Domain<'a>(&'a mut Chests);

fn encode(c: &Chests) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend_from_slice(&(c.entries().len() as u32).to_le_bytes());
    for (p, chest) in c.entries() {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        out.extend_from_slice(&(chest.slots().len() as u32).to_le_bytes());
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
        let end = at.checked_add(n).ok_or("箱子存档长度溢出")?;
        let part = bytes.get(at..end).ok_or("箱子存档被截断")?;
        at = end;
        Ok(part)
    };
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let version = next(1)?[0];
    if version != 1 && version != VERSION {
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
        let mut chest = Chest::new(slots, limit);
        for i in 0..slots {
            let (item, count) = (word(next(4)?), word(next(4)?));
            if count > 0 {
                chest.set_slot(i, Some(ChestStack { item, count }));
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

impl Chests {
    /// 把箱子状态写进存储，返回失败的域和原因。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let d = Domain(self);
        save_all(store, &[&d])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原箱子状态；没存过时保持原样。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut d = Domain(self);
        load_all(store, &mut [&mut d])
    }
}

/// 按当前物品表的最大堆叠创建底座箱子，有存档时读回 `"chests"` 域。
pub(crate) fn open(
    registry: &dyn BlockRegistry,
    items: &ItemRegistry,
    saving: Option<&Saving>,
) -> Chests {
    let limit = (0..items.len() as u32)
        .map(|i| items.max_stack(ItemId(i)))
        .max()
        .unwrap_or(64);
    let mut chests = Chests::new(registry, limit);
    if let Some(s) = saving {
        for problem in s.with_store(|store| chests.load_state(store)) {
            eprintln!("存档里的箱子读不出：{problem}");
        }
    }
    chests
}
