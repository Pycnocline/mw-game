//! 工厂窗口操作的暂存差量与计划。

use crate::base::{BasePlans, BaseStages};
use mw_mod_factory::{FactoryStage, Plan};

/// 各域暂存差量：玩家域在 `base.player`，工厂域在 `factory`。
#[derive(Clone, Debug, Default)]
pub struct FactoryStages {
    /// 基础四域差量，这里只有玩家域非空。
    pub base: BaseStages,
    /// 工厂域差量。
    pub factory: FactoryStage,
}

/// 检查阶段产出的计划。
#[derive(Clone, Debug, Default)]
pub struct FactoryPlans {
    /// 基础四域计划，这里只有玩家域。
    pub base: BasePlans,
    /// 工厂域计划，件数已截断。
    pub factory: Option<Plan>,
}
