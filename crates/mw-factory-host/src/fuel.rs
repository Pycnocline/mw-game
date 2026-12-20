//! 发电机燃料只读视图：给窗口读油箱和可烧的物品，写入仍走 [`Industry::add_fuel`]。

use crate::industry::Industry;
use mw_world::BlockPos;

/// 一台发电机油箱的快照。能量单位与电网一致（毫单位）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorFuel {
    /// 当前油箱能量。
    pub fuel: u64,
    /// 油箱上限。
    pub cap: u64,
    /// 能烧的物品键。
    pub fuel_keys: Vec<String>,
}

impl Industry {
    /// `pos` 是否是发电机（电网里的电源终端）。
    pub fn is_generator(&self, pos: BlockPos) -> bool {
        self.generator_fuel(pos).is_some()
    }

    /// 发电机油箱快照；不是发电机或没有油箱（风、光）返回 `None`。
    pub fn generator_fuel(&self, pos: BlockPos) -> Option<GeneratorFuel> {
        let f = &self.shop.factory;
        let v = f
            .power
            .generator_view(f.plant.grid(), f.plant.flows(), pos)?;
        if v.free {
            return None;
        }
        Some(GeneratorFuel {
            fuel: v.fuel,
            cap: v.fuel_cap,
            fuel_keys: v
                .fuel_items
                .iter()
                .map(|(id, _)| self.items().get(mw_items::ItemId(*id)).key.clone())
                .collect(),
        })
    }
}
