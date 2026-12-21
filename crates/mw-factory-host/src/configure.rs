//! 设置管件：入口过滤与分拣名单，单机与服务端共用 [`Industry::configure`]。
//!
//! 设置文本是带类型前缀的一行（见 `mw_mod_factory::op`）：`filter:<键,键>` 设这一格所在线的
//! 入口白名单，`list:<出口序号>:<键,键>` 设分拣管一个出口的白名单。新的管件设置在
//! [`Parsed`] 里加一个分支，核对（[`Industry::configurable`]）与落地（[`Industry::configure`]）
//! 共用同一个解析，窗口读回用 [`Industry::config_of`]。

use crate::industry::Industry;
use mw_mod_factory::{parse_filter, parse_list};
use mw_world::BlockPos;

/// 解析后的设置。
enum Parsed {
    /// 入口过滤，物品是登记键。
    Filter(Vec<u32>),
    /// 分拣名单：出口序号与物品。
    List(u8, Vec<u32>),
}

impl Industry {
    fn resolve(&self, keys: &[&str]) -> Result<Vec<u32>, String> {
        keys.iter()
            .map(|n| {
                let key = n.strip_prefix("base:").unwrap_or(n);
                self.items()
                    .id(key)
                    .map(|i| i.0)
                    .ok_or_else(|| format!("未知物品 {n}"))
            })
            .collect()
    }

    fn parse_config(&self, spec: &str) -> Result<Parsed, String> {
        if let Some(keys) = parse_filter(spec) {
            return Ok(Parsed::Filter(self.resolve(&keys)?));
        }
        if let Some((exit, keys)) = parse_list(spec) {
            return Ok(Parsed::List(exit, self.resolve(&keys)?));
        }
        Err(format!("不认识的设置 {spec}"))
    }

    /// 这格管件能否接受设置 `spec`，不改任何状态；拒绝条件与 `set_filter`、`set_list` 一致。
    pub fn configurable(&self, cell: BlockPos, spec: &str) -> bool {
        let fits = |ids: &[u32]| ids.len() <= mw_mod_logistics::site::MAX_ITEMS;
        self.pipes.has_cell(cell)
            && match self.parse_config(spec) {
                Ok(Parsed::Filter(ids)) => fits(&ids),
                Ok(Parsed::List(exit, ids)) => {
                    exit < mw_mod_logistics::site::MAX_EXITS && fits(&ids)
                }
                Err(_) => false,
            }
    }

    /// 给一格管件设置 `spec`。核对与落地用同一份解析，单机与服务端共用。
    pub fn configure(&mut self, cell: BlockPos, spec: &str) -> Result<(), String> {
        match self.parse_config(spec)? {
            Parsed::Filter(ids) => self.pipes.set_filter(cell, &ids),
            Parsed::List(exit, ids) => self.pipes.set_list(cell, exit, &ids),
        }
        .map_err(|e| format!("{cell:?} 设置被拒绝：{e:?}"))
    }

    /// 一格管件上现有的设置，用 [`Industry::configure`] 的文本编码，窗口用它回显。
    /// 入口过滤总在第一行；分拣名单每个设过的出口一行，按出口序号排序。
    pub fn config_of(&self, cell: BlockPos) -> Vec<String> {
        let keys = |ids: &[u32]| -> Vec<String> {
            let items = self.items();
            ids.iter()
                .map(|&i| items.get(mw_items::ItemId(i)).key.clone())
                .collect()
        };
        let mut out = vec![format!(
            "{}{}",
            mw_mod_factory::FILTER_PREFIX,
            keys(self.pipes.filter_at(cell)).join(",")
        )];
        for (_, exit, ids) in self.pipes.lists().filter(|r| r.0 == cell) {
            out.push(format!(
                "{}{exit}:{}",
                mw_mod_factory::LIST_PREFIX,
                keys(ids).join(",")
            ));
        }
        out
    }
}
