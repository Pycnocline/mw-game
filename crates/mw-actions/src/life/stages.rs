//! 暂存差量与计划的合集：基础的加上体征、饮食、环境。

use super::{DieNote, RelicPlan};
use crate::base::{BasePlans, BaseStages};
use mw_mod_containers::Plan as ContainersPlan;
use mw_mod_diet::{DietStage, Plan as DietPlan};
use mw_mod_environment::{EnvironmentStage, Op as EnvOp};
use mw_mod_vitals::{Plan as VitalsPlan, VitalsStage};

/// 各域暂存差量。绝对写入，由宿主按操作表顺序提交，见 [`super::commit_life`]。
#[derive(Clone, Debug, Default)]
pub struct LifeStages {
    /// 基础四域差量。
    pub base: BaseStages,
    /// 体征域差量。
    pub vitals: VitalsStage,
    /// 饮食域差量。
    pub diet: DietStage,
    /// 环境域差量。
    pub env: EnvironmentStage,
}

/// 检查阶段产出的各域计划。
#[derive(Clone, Debug, Default)]
pub struct LifePlans {
    /// 基础四域计划（玩家、地形各一份；容器的多步计划在 `boxes`）。
    pub base: BasePlans,
    /// 体征域计划，按应用顺序。
    pub vitals: Vec<VitalsPlan>,
    /// 饮食域计划，按应用顺序。
    pub diet: Vec<DietPlan>,
    /// 环境域计划。
    pub env: Vec<EnvOp>,
    /// 容器域的有序计划（遗物箱先创建再放入）。
    pub boxes: Vec<ContainersPlan>,
    /// 死亡处理的结论，仅死亡操作有。
    pub die: Option<DieNote>,
}

impl LifePlans {
    /// 本次死亡处理放下的遗物箱计划。
    pub fn relic(&self) -> Option<&RelicPlan> {
        self.die.as_ref().and_then(|d| d.relic.as_ref())
    }
}
