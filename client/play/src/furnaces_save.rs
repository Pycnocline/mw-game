//! 底座熔炉的 `"furnaces"` 存档域编解码（v1，按物品字符串 `key` 存储）。
//! 旧存档缺少该域时加载为空集合。

use crate::furnaces::{Furnace, FurnaceStack, Furnaces};
use crate::saving::Saving;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_world::{BlockPos, BlockRegistry};

const VERSION: u8 = 1;
const DOMAIN: &str = "furnaces";

struct SaveDomain<'a> {
    furnaces: &'a mut Furnaces,
    items: &'a ItemRegistry,
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize) as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&bytes[..usize::from(len)]);
}

fn push_slot(out: &mut Vec<u8>, slot: Option<FurnaceStack>, items: &ItemRegistry) {
    match slot {
        Some(s) if s.count > 0 && (s.item as usize) < items.len() => {
            let key = &items.get(ItemId(s.item)).key;
            push_str(out, key);
            out.extend_from_slice(&s.count.to_le_bytes());
        }
        _ => {
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    }
}

fn encode(furnaces: &Furnaces, items: &ItemRegistry) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend_from_slice(&(furnaces.entries().len() as u32).to_le_bytes());
    for (p, f) in furnaces.entries() {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let g = f.read().unwrap_or_else(|e| e.into_inner());
        out.extend_from_slice(&g.fuel_left_ms.to_le_bytes());
        out.extend_from_slice(&g.fuel_max_ms.to_le_bytes());
        out.extend_from_slice(&g.progress_ms.to_le_bytes());
        out.extend_from_slice(&g.duration_ms.to_le_bytes());
        push_str(&mut out, g.active_recipe.as_deref().unwrap_or(""));
        push_slot(&mut out, g.inputs[0], items);
        push_slot(&mut out, g.inputs[1], items);
        push_slot(&mut out, g.fuel, items);
        push_slot(&mut out, g.output, items);
    }
    out
}

fn decode(bytes: &[u8], items: &ItemRegistry) -> Result<Vec<(BlockPos, Furnace)>, String> {
    let mut at = 0usize;
    let mut next = |n: usize| -> Result<&[u8], String> {
        let end = at.checked_add(n).ok_or("熔炉存档长度溢出")?;
        let part = bytes.get(at..end).ok_or("熔炉存档被截断")?;
        at = end;
        Ok(part)
    };
    let u16_le = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let u32_le = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let u64_le = |b: &[u8]| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    let version = next(1)?[0];
    if version != VERSION {
        return Err(format!("熔炉存档版本不认识：{version}"));
    }
    let n = u32_le(next(4)?);
    let mut out = Vec::with_capacity(n.min(1024) as usize);
    for _ in 0..n {
        let pos = BlockPos::new(
            u32_le(next(4)?) as i32,
            u32_le(next(4)?) as i32,
            u32_le(next(4)?) as i32,
        );
        let fuel_left_ms = u64_le(next(8)?);
        let fuel_max_ms = u64_le(next(8)?);
        let progress_ms = u64_le(next(8)?);
        let duration_ms = u64_le(next(8)?);
        let rec_len = usize::from(u16_le(next(2)?));
        let active_recipe = if rec_len == 0 {
            None
        } else {
            let s = std::str::from_utf8(next(rec_len)?).map_err(|_| "熔炉配方名不是有效 UTF-8")?;
            Some(s.to_string())
        };
        let mut slots = [None; 4];
        for slot in &mut slots {
            let key_len = usize::from(u16_le(next(2)?));
            if key_len == 0 {
                continue;
            }
            let key =
                std::str::from_utf8(next(key_len)?).map_err(|_| "熔炉物品键不是有效 UTF-8")?;
            let count = u32_le(next(4)?);
            if count == 0 {
                continue;
            }
            match items.id(key) {
                Some(id) => {
                    *slot = Some(FurnaceStack { item: id.0, count });
                }
                None => {
                    eprintln!("熔炉存档里的物品键 {key} 当前不存在，已跳过该槽");
                }
            }
        }
        out.push((
            pos,
            Furnace {
                inputs: [slots[0], slots[1]],
                fuel: slots[2],
                output: slots[3],
                fuel_left_ms,
                fuel_max_ms,
                active_recipe,
                progress_ms,
                duration_ms,
            },
        ));
    }
    if at != bytes.len() {
        return Err("熔炉存档末尾有多余的字节".into());
    }
    Ok(out)
}

impl Persist for SaveDomain<'_> {
    fn domain(&self) -> &'static str {
        DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        encode(self.furnaces, self.items)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let list = decode(bytes, self.items)?;
        for (pos, furnace) in list {
            self.furnaces.restore(pos, furnace);
        }
        Ok(())
    }
}

impl Furnaces {
    /// 把熔炉状态写进存储，返回失败的域和原因。
    pub fn save_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let d = SaveDomain {
            furnaces: self,
            items,
        };
        save_all(store, &[&d])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原熔炉状态；没存过时保持为空。
    pub fn load_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut d = SaveDomain {
            furnaces: self,
            items,
        };
        load_all(store, &mut [&mut d])
    }
}

/// 构造底座熔炉集合，有存档时读回 `"furnaces"` 域。
pub(crate) fn open(
    registry: &dyn BlockRegistry,
    items: &ItemRegistry,
    saving: Option<&Saving>,
) -> Furnaces {
    let mut furnaces = Furnaces::new(registry);
    if let Some(s) = saving {
        for problem in s.with_store(|store| furnaces.load_state(store, items)) {
            eprintln!("存档里的熔炉读不出：{problem}");
        }
    }
    furnaces
}
