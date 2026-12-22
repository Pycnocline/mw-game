//! 分层储能塔在电网里的位置：一个储能（`mw_power::Store`），容量随层数。
//!
//! 并网、出力优先级、充电来源由 `Store` 的端口与设置决定；本类型管层数、加层拆层保护，
//! 以及面板读数（“充满/耗尽时刻”）。电网把储能按下标记账，换层数时旧储能退役、新储能
//! 带着原存量接上，所以对外只认 [`TowerSite::store`] 当前下标。

use mw_endgame::vault_tower::{capacity_units, Eta, LayerError, MAX_LAYERS};
use mw_power::{Allocation, ChargeMode, Grid, Port, Store};

const MILLI: u64 = 1000;

pub struct TowerSite {
    port: Port,
    layers: u8,
    store: usize,
    charge: ChargeMode,
    priority: u8,
}

impl TowerSite {
    /// 在电网里建一座 `layers` 层的塔，存量 `stored_units` 单位（超出容量时截到容量）。
    pub fn build(
        grid: &mut Grid,
        port: Port,
        layers: u8,
        stored_units: u64,
        charge: ChargeMode,
        priority: u8,
    ) -> TowerSite {
        let layers = layers.clamp(1, MAX_LAYERS);
        let mut t = TowerSite {
            port,
            layers,
            store: 0,
            charge,
            priority,
        };
        t.store = grid.add_store(t.spec());
        grid.set_stored(t.store, stored_units * MILLI);
        t
    }

    fn spec(&self) -> Store {
        Store {
            port: self.port,
            capacity: capacity_units(self.layers) * MILLI,
            leak: 0,
            charge: self.charge,
            priority: self.priority,
            shared: None,
        }
    }

    pub fn layers(&self) -> u8 {
        self.layers
    }

    /// 电网里当前的储能下标。
    pub fn store(&self) -> usize {
        self.store
    }

    pub fn capacity_units(&self) -> u64 {
        capacity_units(self.layers)
    }

    pub fn stored_units(&self, grid: &Grid) -> u64 {
        grid.stored(self.store) / MILLI
    }

    fn rebuild(&mut self, grid: &mut Grid, layers: u8) {
        let held = grid.retire_store(self.store);
        self.layers = layers;
        self.store = grid.add_store(self.spec());
        grid.set_stored(self.store, held);
    }

    /// 加一层：存量不变，容量立即提高。
    pub fn add_layer(&mut self, grid: &mut Grid) -> Result<(), LayerError> {
        if self.layers >= MAX_LAYERS {
            return Err(LayerError::AtMax);
        }
        self.rebuild(grid, self.layers + 1);
        Ok(())
    }

    /// 拆一层：存量高于拆后容量时拒绝，提示还要放出多少单位，不丢能量。
    pub fn remove_layer(&mut self, grid: &mut Grid) -> Result<(), LayerError> {
        if self.layers <= 1 {
            return Err(LayerError::AtMin);
        }
        let cap = capacity_units(self.layers - 1);
        let held = grid.stored(self.store);
        if held > cap * MILLI {
            return Err(LayerError::Drain {
                units: held.div_ceil(MILLI) - cap,
            });
        }
        self.rebuild(grid, self.layers - 1);
        Ok(())
    }

    /// 按这一刻的分配算净流入（毫单位每毫秒，即单位每秒），正为充入。
    pub fn net_per_s(&self, alloc: &Allocation) -> i64 {
        alloc.store_in[self.store] as i64 - alloc.store_out[self.store] as i64
    }

    /// 按这一刻的分配给出“充满/耗尽”还要多少毫秒。
    pub fn eta(&self, grid: &Grid, alloc: &Allocation) -> Eta {
        let net = self.net_per_s(alloc);
        let held = grid.stored(self.store);
        let cap = capacity_units(self.layers) * MILLI;
        match net.cmp(&0) {
            std::cmp::Ordering::Greater => Eta::FullIn((cap - held).div_ceil(net as u64)),
            std::cmp::Ordering::Less => Eta::EmptyIn(held.div_ceil(net.unsigned_abs())),
            std::cmp::Ordering::Equal => Eta::Steady,
        }
    }
}
