//! 分拣管的出口名单：每个出口一份白名单，至多 [`MAX_FILTER`] 项。
//!
//! 名单记在岔口格和出口序号上（出口序号是该岔口各出口段在树里的先后），不占方块编号。
//! 这里只管设置、读取和存档；把名单落到分叉网络的运行引擎上由重建一侧做
//! （`mw_logistics::tree_link::TreeLink::set_list`）。

use super::filter::FilterError;
use super::*;
use mw_logistics::tag::MAX_FILTER;

/// 一个岔口至多有这么多出口。
pub const MAX_EXITS: u8 = 6;

/// 一份名单至多这么多项（过滤与分拣名单同一个上限）。
pub const MAX_ITEMS: usize = MAX_FILTER;

const VERSION: u8 = 1;

impl Pipes {
    /// 这一格是不是物品管（设置名单的前提）。
    pub fn has_cell(&self, cell: BlockPos) -> bool {
        self.cells.contains(&cell)
    }

    /// 设一个出口的白名单，重复项去掉。空名单清除。
    pub fn set_list(&mut self, cell: BlockPos, exit: u8, items: &[u32]) -> Result<(), FilterError> {
        if !self.cells.contains(&cell) || exit >= MAX_EXITS {
            return Err(FilterError::NotAPipe);
        }
        let mut list: Vec<u32> = Vec::with_capacity(items.len());
        for &i in items {
            if i >= self.item_count {
                return Err(FilterError::UnknownItem);
            }
            if !list.contains(&i) {
                list.push(i);
            }
        }
        if list.len() > MAX_FILTER {
            return Err(FilterError::TooLong);
        }
        let key = (cell, exit);
        let ruled = self.rules.remove(&key).is_some();
        let changed = ruled
            | if list.is_empty() {
                self.lists.remove(&key).is_some()
            } else {
                self.lists.insert(key, list.clone()) != Some(list)
            };
        self.touch(changed, cell);
        Ok(())
    }

    /// 一个出口上设的名单，没设返回空。
    pub fn list_at(&self, cell: BlockPos, exit: u8) -> &[u32] {
        self.lists.get(&(cell, exit)).map_or(&[], Vec::as_slice)
    }

    /// 全部名单：岔口格、出口序号、物品编号，按格和序号排序。
    pub fn lists(&self) -> impl Iterator<Item = (BlockPos, u8, &[u32])> {
        self.lists.iter().map(|(&(c, e), l)| (c, e, l.as_slice()))
    }

    /// 管子被拆掉时一并清掉它的名单。
    pub(super) fn forget_lists(&mut self, cell: BlockPos) {
        self.lists.retain(|k, _| k.0 != cell);
    }

    /// 保存所有名单，物品用稳定名称。
    pub fn save_lists(&self, name: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let rows: Vec<_> = self
            .lists
            .iter()
            // 规则算出的名单不存，读档时按规则原文重算。
            .filter(|(k, _)| !self.rules.contains_key(k))
            .filter_map(|(k, l)| {
                let names: Option<Vec<String>> = l.iter().map(|&i| name(i)).collect();
                Some((*k, names?))
            })
            .collect();
        let mut out = vec![VERSION];
        out.extend((rows.len() as u32).to_le_bytes());
        for ((p, exit), names) in rows {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(exit);
            out.push(names.len() as u8);
            for n in names {
                out.extend((n.len() as u16).to_le_bytes());
                out.extend(n.as_bytes());
            }
        }
        out
    }

    /// 读回名单。名称认不出的物品丢掉，整份名单因此变空时这个出口不再限制。
    pub fn load_lists(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("分拣名单存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != VERSION {
            return Err("分拣名单存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let exit = take(1)?[0];
            let count = take(1)?[0] as usize;
            let mut list = Vec::new();
            for _ in 0..count {
                let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?) as usize;
                let name = std::str::from_utf8(take(len)?).map_err(|_| "物品名不是文本")?;
                if let Some(i) = id(name).filter(|i| !list.contains(i)) {
                    list.push(i);
                }
            }
            list.truncate(MAX_FILTER);
            if !list.is_empty() && exit < MAX_EXITS {
                map.insert((BlockPos::new(c[0], c[1], c[2]), exit), list);
            }
        }
        if !r.is_empty() {
            return Err("分拣名单存档有多余数据".into());
        }
        self.lists = map;
        self.mark_dirty();
        Ok(())
    }
}
