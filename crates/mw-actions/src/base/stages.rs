//! 各域暂存差量与计划的合集，每个域一个字段。

use mw_mod_containers::{ContainersStage, Plan as ContainersPlan};
use mw_mod_drops::{DropsStage, Plan as DropsPlan};
use mw_mod_player::{Plan as PlayerPlan, PlayerStage};
use mw_mod_terrain::{TerrainPlan, TerrainStage};

/// 玩家域在一次操作里的有序计划。一个操作可能对同一玩家做多步（磨损、掉落入包）。
pub type PlayerPlans = Vec<PlayerPlan>;

/// 各域暂存差量。绝对写入，由宿主按操作表顺序提交。
#[derive(Clone, Debug, Default)]
pub struct BaseStages {
    /// 玩家域差量。
    pub player: PlayerStage,
    /// 地形域差量。
    pub terrain: TerrainStage,
    /// 容器域差量。
    pub containers: ContainersStage,
    /// 掉落域差量。
    pub drops: DropsStage,
}

/// 检查阶段产出的各域计划，`None` 表示本操作没有触及该域。
#[derive(Clone, Debug, Default)]
pub struct BasePlans {
    pub(crate) disposal: Option<super::disposal::Plan>,
    /// 单格归属或授权变更。内部 None 表示拆除。
    pub access: Option<([i32; 3], Option<mw_mod_containers::Access>)>,
    /// 玩家域计划，按应用顺序。
    pub player: Option<PlayerPlans>,
    /// 地形域计划。
    pub terrain: Option<TerrainPlan>,
    /// 容器域计划。
    pub containers: Option<ContainersPlan>,
    /// 掉落域计划。
    pub drops: Option<DropsPlan>,
    /// 同一操作产生的其余掉落域计划（多项产物、额外掉落或超堆叠上限拆分）。
    pub(crate) extra_drops: Vec<DropsPlan>,
}
