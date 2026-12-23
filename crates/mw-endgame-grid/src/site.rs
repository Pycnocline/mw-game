//! 世界里的终局设备登记：按方块格记下每台设备的句柄，供放下、拆掉、存档和界面使用。
//!
//! 本类型不认识方块编号，也不读世界：上层（会话层）在方块放下时按自己的“方块 id 到
//! 设备种类”表调用 `place_*`，把返回的客户端交给电网驱动（`Plant::add_client`），
//! 拆掉时调用 [`Site::remove`]。

use crate::handle::Handle;
use crate::{CatalystUnit, CollectorUnit, ResolverUnit, TowerSite};
use mw_power::{Grid, PowerClient};
use std::collections::BTreeMap;

pub type Cell = [mw_coord::Coord; 3];

/// 存档里的设备种类编号。
pub mod kind {
    pub const RESOLVER: u8 = 1;
    pub const CATALYST: u8 = 2;
    pub const COLLECTOR: u8 = 3;
    pub const TOWER: u8 = 4;
}

enum Entry {
    Resolver(Handle<ResolverUnit>),
    Catalyst(Handle<CatalystUnit>),
    Collector(Handle<CollectorUnit>),
    Tower(TowerSite),
}

#[derive(Default)]
pub struct Site {
    at: BTreeMap<Cell, Entry>,
    clients: BTreeMap<Cell, usize>,
}

impl Site {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    /// 该格上已有设备时返回 `None`，不覆盖。
    pub fn place_resolver(
        &mut self,
        cell: Cell,
        unit: ResolverUnit,
    ) -> Option<Box<dyn PowerClient>> {
        self.put(cell, Entry::Resolver, unit)
    }

    pub fn place_catalyst(
        &mut self,
        cell: Cell,
        unit: CatalystUnit,
    ) -> Option<Box<dyn PowerClient>> {
        self.put(cell, Entry::Catalyst, unit)
    }

    pub fn place_collector(
        &mut self,
        cell: Cell,
        unit: CollectorUnit,
    ) -> Option<Box<dyn PowerClient>> {
        self.put(cell, Entry::Collector, unit)
    }

    fn put<T: PowerClient + 'static>(
        &mut self,
        cell: Cell,
        wrap: impl FnOnce(Handle<T>) -> Entry,
        unit: T,
    ) -> Option<Box<dyn PowerClient>> {
        if self.at.contains_key(&cell) {
            return None;
        }
        let h = Handle::new(unit);
        self.at.insert(cell, wrap(h.clone()));
        Some(Box::new(h))
    }

    /// 储能塔直接进电网；该格已有设备时返回 `false`。
    pub fn place_tower(&mut self, cell: Cell, tower: TowerSite) -> bool {
        if self.at.contains_key(&cell) {
            return false;
        }
        self.at.insert(cell, Entry::Tower(tower));
        true
    }

    pub fn resolver(&self, cell: Cell) -> Option<Handle<ResolverUnit>> {
        match self.at.get(&cell)? {
            Entry::Resolver(h) => Some(h.clone()),
            _ => None,
        }
    }

    pub fn catalyst(&self, cell: Cell) -> Option<Handle<CatalystUnit>> {
        match self.at.get(&cell)? {
            Entry::Catalyst(h) => Some(h.clone()),
            _ => None,
        }
    }

    pub fn collector(&self, cell: Cell) -> Option<Handle<CollectorUnit>> {
        match self.at.get(&cell)? {
            Entry::Collector(h) => Some(h.clone()),
            _ => None,
        }
    }

    pub fn tower_mut(&mut self, cell: Cell) -> Option<&mut TowerSite> {
        match self.at.get_mut(&cell)? {
            Entry::Tower(t) => Some(t),
            _ => None,
        }
    }

    /// 记录该位置设备注册进 `Plant::add_client` 后返回的客户端编号，供拆机时清理。
    pub fn record_client(&mut self, cell: Cell, client_id: usize) -> bool {
        if !self.at.contains_key(&cell) || matches!(self.at.get(&cell), Some(Entry::Tower(_))) {
            return false;
        }
        self.clients.insert(cell, client_id);
        true
    }

    /// 该位置设备对应的 `Plant` 客户端编号（如有记录）。
    pub fn client_id(&self, cell: Cell) -> Option<usize> {
        self.clients.get(&cell).copied()
    }

    /// 拆掉设备并清理其记录的 `Plant` 客户端编号。储能塔会从电网退役并返回所存毫单位，其余返回 0。
    pub fn remove(&mut self, cell: Cell, grid: &mut Grid) -> Option<u64> {
        self.remove_with(cell, grid, |_| {})
    }

    /// 拆掉设备，并在记录有客户端编号时调用 `remove_client(id)`（例如 `|id| { plant.remove_client(id); }`），
    /// 避免退役句柄滞留在驱动列表里。
    pub fn remove_with(
        &mut self,
        cell: Cell,
        grid: &mut Grid,
        remove_client: impl FnOnce(usize),
    ) -> Option<u64> {
        let entry = self.at.remove(&cell)?;
        if let Some(id) = self.clients.remove(&cell) {
            remove_client(id);
        }
        Some(match entry {
            Entry::Resolver(h) => {
                h.retire();
                0
            }
            Entry::Catalyst(h) => {
                h.retire();
                0
            }
            Entry::Collector(h) => {
                h.retire();
                0
            }
            Entry::Tower(t) => grid.retire_store(t.store()),
        })
    }

    /// 每台设备的（位置，种类，字节）。储能塔只存层数，电量由电网自己存。
    pub fn save(&self) -> Vec<(Cell, u8, Vec<u8>)> {
        self.at
            .iter()
            .map(|(c, e)| match e {
                Entry::Resolver(h) => (
                    *c,
                    kind::RESOLVER,
                    h.unit.read().unwrap_or_else(|e| e.into_inner()).snapshot(),
                ),
                Entry::Catalyst(h) => (
                    *c,
                    kind::CATALYST,
                    h.unit.read().unwrap_or_else(|e| e.into_inner()).snapshot(),
                ),
                Entry::Collector(h) => (
                    *c,
                    kind::COLLECTOR,
                    h.unit.read().unwrap_or_else(|e| e.into_inner()).snapshot(),
                ),
                Entry::Tower(t) => (*c, kind::TOWER, vec![t.layers()]),
            })
            .collect()
    }

    /// 读档：设备已经按位置建好后，把字节还给它。种类不符或格式错返回说明。
    pub fn restore(&mut self, cell: Cell, k: u8, bytes: &[u8]) -> Result<(), String> {
        let bad = || format!("{cell:?} 上的设备种类与存档不符");
        match (self.at.get(&cell).ok_or_else(bad)?, k) {
            (Entry::Resolver(h), kind::RESOLVER) => h
                .unit
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .restore(bytes),
            (Entry::Catalyst(h), kind::CATALYST) => h
                .unit
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .restore(bytes),
            (Entry::Collector(h), kind::COLLECTOR) => h
                .unit
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .restore(bytes),
            (Entry::Tower(t), kind::TOWER) => {
                // 塔的容量在建塔时按层数进了电网，所以读档先按存档层数建塔，这里只核对。
                match bytes.first() {
                    Some(&l) if l == t.layers() => Ok(()),
                    _ => Err(format!("{cell:?} 的塔层数与存档不符")),
                }
            }
            _ => Err(bad()),
        }
    }
}
