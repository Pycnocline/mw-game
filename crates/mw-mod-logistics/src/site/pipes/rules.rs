//! 按规则卡片设的名单。
//!
//! 规则由宿主判定成物品编号集合，这里只把集合放进入口过滤或出口名单，并记下原文供回显和存档。
//! 集合不设项数上限；空集合记成 [`NOTHING`]，表示什么都不放行（空名单的含义是不过滤）。
//! 存档只存原文，读档后由宿主按当前物品表重算。

use super::filter::FilterError;
use super::lists::MAX_EXITS;
use super::*;
use mw_logistics::junction::NOTHING;

/// 名单位置：这一格所在线的入口。出口名单用出口序号。
pub const ENTRY_SLOT: u8 = u8::MAX;

const VERSION: u8 = 1;

impl Pipes {
    /// 把规则算出的集合设到 `cell` 的 `slot` 上，`source` 是规则原文。
    pub fn set_rule(
        &mut self,
        cell: BlockPos,
        slot: u8,
        source: &str,
        items: &[u32],
    ) -> Result<(), FilterError> {
        if !self.cells.contains(&cell) || (slot != ENTRY_SLOT && slot >= MAX_EXITS) {
            return Err(FilterError::NotAPipe);
        }
        if items.iter().any(|&i| i >= self.item_count) {
            return Err(FilterError::UnknownItem);
        }
        let mut list = items.to_vec();
        list.sort_unstable();
        list.dedup();
        if list.is_empty() {
            list.push(NOTHING);
        }
        let text = self.rules.insert((cell, slot), source.to_owned());
        let old = if slot == ENTRY_SLOT {
            self.filters.insert(cell, list.clone())
        } else {
            self.lists.insert((cell, slot), list.clone())
        };
        let changed = old.as_ref() != Some(&list) || text.as_deref() != Some(source);
        self.touch(changed, cell);
        Ok(())
    }

    /// 这个位置上的规则原文。
    pub fn rule_at(&self, cell: BlockPos, slot: u8) -> Option<&str> {
        self.rules.get(&(cell, slot)).map(String::as_str)
    }

    /// 全部规则：格子、位置、原文，按格和位置排序。
    pub fn rules(&self) -> impl Iterator<Item = (BlockPos, u8, &str)> {
        self.rules.iter().map(|(&(c, s), t)| (c, s, t.as_str()))
    }

    /// 保存规则原文。
    pub fn save_rules(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.rules.len() as u32).to_le_bytes());
        for (&(p, slot), text) in &self.rules {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(slot);
            out.extend((text.len() as u16).to_le_bytes());
            out.extend(text.as_bytes());
        }
        out
    }

    /// 解出存档里的规则，不改状态：名单要由宿主判定后用 [`Pipes::set_rule`] 放回，
    /// 而且要在过滤和分拣名单读回之后（那两步整表替换）。读档时管格还没流入，
    /// 所以放回用 [`Pipes::restore_rule`]。
    pub fn decode_rules(bytes: &[u8]) -> Result<Vec<(BlockPos, u8, String)>, String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("管线规则存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != VERSION {
            return Err("管线规则存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut rows = Vec::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let slot = take(1)?[0];
            let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?) as usize;
            let text = std::str::from_utf8(take(len)?).map_err(|_| "规则不是文本")?;
            rows.push((BlockPos::new(c[0], c[1], c[2]), slot, text.to_owned()));
        }
        if !r.is_empty() {
            return Err("管线规则存档有多余数据".into());
        }
        Ok(rows)
    }

    /// 读档时放回一条规则，不要求管格已经流入。
    pub fn restore_rule(&mut self, cell: BlockPos, slot: u8, source: String, items: Vec<u32>) {
        let list = if items.is_empty() {
            vec![NOTHING]
        } else {
            items
        };
        if slot == ENTRY_SLOT {
            self.filters.insert(cell, list);
        } else if slot < MAX_EXITS {
            self.lists.insert((cell, slot), list);
        } else {
            return;
        }
        self.rules.insert((cell, slot), source);
        self.mark_dirty();
    }
}
