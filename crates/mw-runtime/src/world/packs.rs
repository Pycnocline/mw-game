//! 玩法包装配计划与存档包版本记录在世界实例上的存取入口。

use super::World;
use crate::module::{MissingPackPolicy, PackPlan, SavedPacks};
use crate::persist::{load_world_with_policy, LoadReport, SaveError};
use mw_save::StateStore;

impl World {
    /// 当前世界绑定的玩法包装配计划（若已设定）。
    pub fn pack_plan(&self) -> Option<&PackPlan> {
        self.pack_plan.as_ref()
    }

    /// 绑定或更新当前世界的玩法包装配计划，供后续存档与读档核对使用。
    pub fn set_pack_plan(&mut self, plan: PackPlan) {
        self.pack_plan = Some(plan);
    }

    /// 最近一次读档记录的玩法包及版本（含当前休眠的包）。
    pub fn saved_packs(&self) -> &SavedPacks {
        &self.saved_packs
    }

    pub(crate) fn saved_packs_for_save(&self) -> SavedPacks {
        match &self.pack_plan {
            Some(plan) => self.saved_packs.merge_with_plan(plan),
            None => self.saved_packs.clone(),
        }
    }

    /// 按显式玩法包装配计划与缺失策略读档；拒绝或降级时世界状态保持不变。
    pub fn load_with_policy(
        &mut self,
        store: &mut dyn StateStore,
        plan: &PackPlan,
        policy: MissingPackPolicy,
    ) -> Result<LoadReport, SaveError> {
        load_world_with_policy(self, store, plan, policy)
    }
}
