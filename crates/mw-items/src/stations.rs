//! 配方站的附加资料：设备等级，以及不进物品配方表的流体配方。
//! 由持有设备数据的包装配，界面只读；物品和液体都用标识指代。

use std::collections::BTreeMap;

/// 一条流体配方。液体按毫升计，`energy` 是整批能量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidRecipe {
    /// 配方站标识。
    pub station: String,
    /// 流体输入：（流体标识，毫升）。
    pub fluids_in: Vec<(String, u32)>,
    /// 流体输出：（流体标识，毫升）。
    pub fluids_out: Vec<(String, u32)>,
    /// 物品输入：（物品标识，件数）。
    pub items_in: Vec<(String, u32)>,
    /// 物品输出：（物品标识，件数）。
    pub items_out: Vec<(String, u32)>,
    /// 耗时，单位为游戏毫秒。
    pub time_ms: u32,
    /// 整批能量。
    pub energy: u32,
}

/// 配方站等级与流体配方的集合。
#[derive(Clone, Debug, Default)]
pub struct StationBook {
    tiers: BTreeMap<String, u8>,
    fluids: Vec<FluidRecipe>,
}

impl StationBook {
    /// 登记一台设备能跑 `station` 的配方；多台时记最低等级。
    pub fn add_station(&mut self, station: &str, tier: u8) {
        let t = self.tiers.entry(station.to_owned()).or_insert(tier);
        *t = (*t).min(tier);
    }

    /// 登记一条流体配方。
    pub fn add_fluid(&mut self, recipe: FluidRecipe) {
        self.fluids.push(recipe);
    }

    /// 能跑该配方站的最低设备等级。
    pub fn tier(&self, station: &str) -> Option<u8> {
        self.tiers.get(station).copied()
    }

    /// 全部流体配方，按登记顺序。
    pub fn fluids(&self) -> &[FluidRecipe] {
        &self.fluids
    }
}
