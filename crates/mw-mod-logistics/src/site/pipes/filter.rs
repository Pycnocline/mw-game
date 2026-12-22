//! 管线入口的物品过滤：玩家给一格管子设白名单，整条线的入口只取名单里的物品。
//!
//! 名单记在格子上（和标签、箭头一样不占方块编号），线重建后照常生效。名单为空等于不过滤。
//! 管线入口拒收的物品根本不进管子，也就不会停在末端挡住后面的货。已经在管里的货不受影响。

use super::*;
use mw_logistics::conduit::Special;
use mw_logistics::logistics_transfer_nodes::FILTER_MAX;
use mw_logistics::tag::MAX_FILTER;

/// 设置过滤时被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterError {
    /// 这一格不是物品管。
    NotAPipe,
    /// 名单超过 [`MAX_FILTER`] 项。
    TooLong,
    /// 名单里有物品表之外的编号。
    UnknownItem,
}

const VERSION: u8 = 1;

impl Pipes {
    /// 设这一格所在线的入口白名单，重复项去掉。空名单清除过滤。
    pub fn set_filter(&mut self, cell: BlockPos, items: &[u32]) -> Result<(), FilterError> {
        if !self.cells.contains(&cell) {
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
        let max = if self.special_at(cell) == Some(Special::Filter) {
            FILTER_MAX
        } else {
            MAX_FILTER
        };
        if list.len() > max {
            return Err(FilterError::TooLong);
        }
        let ruled = self.rules.remove(&(cell, ENTRY_SLOT)).is_some();
        let changed = ruled
            | if list.is_empty() {
                self.filters.remove(&cell).is_some()
            } else {
                self.filters.insert(cell, list.clone()) != Some(list)
            };
        self.touch(changed, cell);
        Ok(())
    }

    /// 这一格上设的白名单，没设返回空。
    pub fn filter_at(&self, cell: BlockPos) -> &[u32] {
        self.filters.get(&cell).map_or(&[], Vec::as_slice)
    }

    /// 管子被拆掉时一并清掉它的名单。
    pub(super) fn forget_filter(&mut self, cell: BlockPos) {
        self.filters.remove(&cell);
        self.limits.remove(&cell);
        self.rules.retain(|k, _| k.0 != cell);
    }

    /// 重建后把名单落到碰过的线的入口上。一条线里多格有名单时取最先扫到的那一格。
    pub(super) fn apply_filters(&mut self) {
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        let lines = self.runs.iter().zip(links.items.iter_mut());
        for (run, link) in lines.filter(|(r, _)| r.fresh) {
            link.line.whitelist = run
                .chain
                .cells
                .iter()
                .find_map(|c| self.filters.get(c))
                .cloned()
                .unwrap_or_default();
            // 有泵时线不自己取货，名单要给泵。
            if let Some(pump) = &mut link.pump {
                pump.whitelist = link.line.whitelist.clone();
            }
        }
        drop(links);
        self.apply_limits();
        self.runs.iter_mut().for_each(|r| r.fresh = false);
    }

    /// 保存所有名单，物品用稳定名称。
    pub fn save_filters(&self, name: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let mut out = vec![VERSION];
        let rows: Vec<_> = self
            .filters
            .iter()
            // 规则算出的名单不存，读档时按规则原文重算。
            .filter(|(p, _)| !self.rules.contains_key(&(**p, ENTRY_SLOT)))
            .filter_map(|(p, l)| {
                let names: Option<Vec<String>> = l.iter().map(|&i| name(i)).collect();
                Some((*p, names?))
            })
            .collect();
        out.extend((rows.len() as u32).to_le_bytes());
        for (p, names) in rows {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(names.len() as u8);
            for n in names {
                out.extend((n.len() as u16).to_le_bytes());
                out.extend(n.as_bytes());
            }
        }
        out
    }

    /// 读回名单。名称认不出的物品丢掉，整格名单因此变空时这一格不再过滤。
    pub fn load_filters(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("管线过滤存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != VERSION {
            return Err("管线过滤存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let count = take(1)?[0] as usize;
            let mut list = Vec::new();
            for _ in 0..count {
                let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?) as usize;
                let name = std::str::from_utf8(take(len)?).map_err(|_| "物品名不是文本")?;
                if let Some(i) = id(name).filter(|i| !list.contains(i)) {
                    list.push(i);
                }
            }
            list.truncate(FILTER_MAX);
            if !list.is_empty() {
                map.insert(BlockPos::new(c[0], c[1], c[2]), list);
            }
        }
        if !r.is_empty() {
            return Err("管线过滤存档有多余数据".into());
        }
        self.filters = map;
        self.mark_dirty();
        Ok(())
    }
}
