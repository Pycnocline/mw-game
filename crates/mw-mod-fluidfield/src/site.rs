//! 有地形的工场与井口系统共享同一份井账，泵通过工厂的来源闸门领取流体。
use crate::{FieldSnapshot, Wells, DOMAIN};
use mw_machine::{Factory, FluidId};
use mw_runtime::{StateStore, StoreError, System};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 现场接线持有闸门和账本。外层只能推进到绝对时刻，重复结算不会再恢复储量。
pub struct WellSite(Arc<RwLock<Wells>>);

impl WellSite {
    /// 使用现场物料表已有的稳定流体名绑定来源，只给具备流体输出罐的机器挂闸门，
    /// 不干扰普通干燥加工机器进入并行窗口。
    pub fn install(factory: &mut Factory, seed: i64, names: BTreeMap<FluidId, String>) -> Self {
        let wells = Arc::new(RwLock::new(Wells::new(seed, names)));
        factory.set_source_gate(wells.clone());
        Self(wells)
    }

    /// 显式把当前井口闸门挂到指定位置的机器上（并随重建保留）。
    pub fn attach_at(&self, factory: &mut Factory, pos: mw_world::BlockPos) -> bool {
        factory.set_gate_at(pos, self.0.clone())
    }

    /// 解除指定位置机器的井口闸门。
    pub fn detach_at(&self, factory: &mut Factory, pos: mw_world::BlockPos) -> bool {
        factory.clear_gate_at(pos)
    }

    /// 当前储量账本时间。旧档仅有储量时为零。
    pub fn now_ms(&self) -> u64 {
        self.0.read().unwrap_or_else(|e| e.into_inner()).now
    }

    /// 在工厂开工前推进到本轮约定的结算时刻，拒绝重复计时。
    pub fn settle_to(&self, now: u64) -> bool {
        let mut wells = self.0.write().unwrap_or_else(|e| e.into_inner());
        let elapsed = now.saturating_sub(wells.now);
        if elapsed == 0 {
            return false;
        }
        wells.advance(elapsed);
        true
    }

    /// 井口的余量、冷却和共享储量，来自实际给料的账本。
    pub fn snapshot(&self) -> FieldSnapshot {
        self.0.read().unwrap_or_else(|e| e.into_inner()).snapshot()
    }

    /// 读旧储量域或带井口设备状态的新域。
    pub fn load(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store.read_state(DOMAIN).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .load(&bytes)
    }

    /// 沿用旧存档域，保证同一处井的欠量只写一次。
    pub fn save(&self, store: &mut dyn StateStore) -> Result<(), StoreError> {
        let bytes = self.0.read().unwrap_or_else(|e| e.into_inner()).save();
        store.write_state(DOMAIN, &bytes)
    }
}
