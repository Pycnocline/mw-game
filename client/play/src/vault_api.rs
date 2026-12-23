//! 游戏会话对外的库网终端入口：界面按终端位置查看、存入、取出。
//!
//! 物品名取自底座自己的物品表，调用方不用同时借用两个部分。

use crate::game::VoxelGame;
use crate::hopper::Local;
use mw_vault::media::Medium;
use mw_vault::terminal::{Denied, Entry, Terminal};
use mw_vault::Key;
use mw_vault_host::{box_put, box_stock, box_take};
use mw_world::BlockPos;

impl VoxelGame {
    /// 终端上看到的条目。终端不在线或库网未启用时为 `None`。
    pub fn vault_entries(&mut self, term: BlockPos, view: &Terminal) -> Option<Vec<Entry>> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let items = p.base.items.clone();
        let factory = p.factory.as_ref();
        let vault = p.vault.as_mut()?;
        let mut boxes = Local {
            base: &mut p.base,
            world: self.dim.streamer.world(),
            registry: &*self.registry,
            at_ms: 0,
        };
        let near = vault.external_boxes(term, &mut boxes);
        let extra = box_stock(&mut boxes, &near, &items);
        let name = |m, k| match m {
            Medium::Fluid => crate::vault::fluid_display(factory, k),
            Medium::Item => crate::vault::display_name(&items, m, k),
        };
        vault.entries_with(term, view, &name, &extra)
    }

    /// 终端所在网络里物品盘的占用。库网未启用时全为 0。
    pub fn vault_disk_use(&mut self, term: BlockPos) -> mw_vault_host::DiskUse {
        let vault = self.dim.simulation.state().vault.as_ref();
        vault.map_or_else(Default::default, |v| v.disk_use(term))
    }

    /// 挨着储罐的导出口换下一种要送的液体，含义同 `VaultNet::cycle_port_fluid`。
    pub fn cycle_port_fluid(&mut self, port: BlockPos) -> Option<Option<u32>> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let state = p.factory.as_mut()?;
        let world = self.dim.streamer.world();
        p.vault.as_mut()?.cycle_port_fluid(port, (state, world))
    }

    /// 存入终端所在的网络，返回存入量，装不下的留在手上。库网未启用时返回 `None`。
    /// 盘装不下的物品进外接口旁的箱子。
    pub fn vault_put(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
    ) -> Option<Result<u64, Denied>> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let items = p.base.items.clone();
        let vault = p.vault.as_mut()?;
        // 经随身终端打开的窗口，没电就不能动货。
        let remote = vault.pocket_is_remote(term);
        if remote && !vault.pocket_spend(0) {
            return Some(Ok(0));
        }
        let disks = vault.put(term, medium, key, n)?;
        let stored = *disks.as_ref().unwrap_or(&0);
        if medium != Medium::Item || stored >= n {
            return Some(disks);
        }
        let mut boxes = Local {
            base: &mut p.base,
            world: self.dim.streamer.world(),
            registry: &*self.registry,
            at_ms: 0,
        };
        let near = vault.external_boxes(term, &mut boxes);
        let boxed = box_put(&mut boxes, &near, key, n - stored, &items);
        Some(match boxed {
            0 => disks,
            _ => Ok(stored + boxed),
        })
    }

    /// 从网络取出至多 `n`，不超过 `limit`。库网未启用时返回 `None`。
    /// 盘里不够的从外接口旁的箱子拿。
    pub fn vault_take(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
        limit: u64,
    ) -> Option<Result<u64, Denied>> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let items = p.base.items.clone();
        let vault = p.vault.as_mut()?;
        if vault.pocket_is_remote(term) && !vault.pocket_spend(0) {
            return Some(Ok(0));
        }
        let disks = vault.take(term, medium, key, n, limit)?;
        let got = *disks.as_ref().unwrap_or(&0);
        let want = n.min(limit);
        if medium != Medium::Item || got >= want {
            return Some(disks);
        }
        let mut boxes = Local {
            base: &mut p.base,
            world: self.dim.streamer.world(),
            registry: &*self.registry,
            at_ms: 0,
        };
        let near = vault.external_boxes(term, &mut boxes);
        let boxed = box_take(&mut boxes, &near, key, want - got, &items);
        Some(match boxed {
            0 => disks,
            _ => Ok(got + boxed),
        })
    }
}

/// 终端页的查询条件，只用普通类型，界面外壳不必认识库网。
#[derive(Clone, Debug, Default)]
pub struct VaultFilter {
    pub search: String,
    pub items: bool,
    pub fluids: bool,
    pub by_count: bool,
    pub descending: bool,
}

/// 终端页的一行库存。流体数量是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLine {
    pub key: u32,
    pub fluid: bool,
    pub name: String,
    pub count: u64,
    pub craftable: bool,
}

impl VoxelGame {
    /// 按条件列出终端所在网络的库存。终端不在线时为 `None`。
    pub fn vault_lines(&mut self, term: BlockPos, f: &VaultFilter) -> Option<Vec<VaultLine>> {
        use mw_vault::terminal::{Sort, Tab};
        let view = Terminal {
            tab: match (f.items, f.fluids) {
                (true, false) => Tab::Items,
                (false, true) => Tab::Fluids,
                _ => Tab::Both,
            },
            search: f.search.clone(),
            sort: if f.by_count { Sort::Count } else { Sort::Name },
            descending: f.descending,
            craftable_only: false,
        };
        let entries = self.vault_entries(term, &view)?;
        let mut lines: Vec<VaultLine> = entries
            .into_iter()
            .map(|e| VaultLine {
                key: e.key,
                fluid: e.medium == Medium::Fluid,
                name: e.name,
                count: e.count,
                craftable: e.craftable,
            })
            .collect();
        if f.items {
            self.add_craftables(term, &f.search, &mut lines);
        }
        Some(lines)
    }

    /// 能下单做的物品打上记号；网络里还没有的排在最后，数量记 0。
    fn add_craftables(&mut self, term: BlockPos, search: &str, lines: &mut Vec<VaultLine>) {
        let needle = search.to_lowercase();
        for key in self.order_craftables(term) {
            if let Some(l) = lines.iter_mut().find(|l| !l.fluid && l.key == key) {
                l.craftable = true;
                continue;
            }
            if key as usize >= self.items().len() {
                continue;
            }
            let def = self.items().get(mw_items::ItemId(key));
            let name = crate::i18n::item_def_name(def);
            if name.to_lowercase().contains(&needle) || def.key.contains(&needle) {
                lines.push(VaultLine {
                    key,
                    fluid: false,
                    name,
                    count: 0,
                    craftable: true,
                });
            }
        }
    }

    /// 取出物品，返回实际取出的件数。网络不在线或没有时为 0。
    pub fn vault_take_item(&mut self, term: BlockPos, key: Key, n: u32) -> u32 {
        match self.vault_take(term, Medium::Item, key, u64::from(n), u64::from(n)) {
            Some(Ok(got)) => got as u32,
            _ => 0,
        }
    }

    /// 存入物品，返回存入的件数，装不下的留给调用方。
    pub fn vault_put_item(&mut self, term: BlockPos, key: Key, n: u32) -> u32 {
        match self.vault_put(term, Medium::Item, key, u64::from(n)) {
            Some(Ok(put)) => put as u32,
            _ => 0,
        }
    }
}

impl VoxelGame {
    /// 右键能开库网窗口的格：终端、通用机柜，或盘架（空手或手持非盘物品开驱动器窗口，手持盘照旧是插入）。
    pub(crate) fn vault_window_target(
        &self,
        p: mw_world::BlockPos,
        survival: Option<&crate::survival::Survival>,
    ) -> Option<mw_world::BlockPos> {
        let holds_disk = survival.is_some_and(|s| {
            s.inv
                .held()
                .is_some_and(|h| crate::vault::disk_for(&s.items.get(h.item).key).is_some())
        });
        self.dim
            .simulation
            .state()
            .vault
            .as_ref()
            .filter(|v| v.is_terminal(p) || (v.is_rack(p) && !holds_disk) || v.cabinet(p).is_some())
            .map(|_| p)
    }
}
