//! 七域只读视图的合集：基础四域加体征、饮食、环境。

use crate::base::BaseViews;
use crate::Lookup;
use mw_mod_diet::{DietRead, DIET_ID};
use mw_mod_environment::{EnvironmentRead, ENVIRONMENT_ID};
use mw_mod_vitals::{VitalsRead, VITALS_ID};
use mw_runtime::action::{Place, Reject, ResKey, Scope, ScopeKey};

/// 生命与世界类操作用的视图。基础四域原样复用 [`BaseViews`]。
#[derive(Clone, Copy)]
pub struct LifeViews<'a> {
    /// 基础四域视图。
    pub base: BaseViews<'a>,
    /// 体征域视图。
    pub vitals: &'a (dyn VitalsRead + 'static),
    /// 饮食域视图。
    pub diet: &'a (dyn DietRead + 'static),
    /// 环境域视图。
    pub env: &'a (dyn EnvironmentRead + 'static),
}

impl LifeViews<'_> {
    /// 玩家在场且活着，否则分别按 `Missing` 与 `Invalid` 拒绝。
    pub(crate) fn alive(&self, player: u64) -> Result<(), Reject> {
        let rec = self.vitals.rec(player).ok_or(Reject::Missing)?;
        if rec.is_dead() {
            return Err(Reject::Invalid("玩家已死亡"));
        }
        Ok(())
    }
}

impl Lookup for LifeViews<'_> {
    fn revision(&self, scope: &Scope) -> Option<u64> {
        match (scope.domain, scope.key) {
            (VITALS_ID, ScopeKey::Player(p)) => self.vitals.rec(p).map(|_| self.vitals.rev(p)),
            (DIET_ID, ScopeKey::Player(p)) => self.diet.diet(p).map(|_| self.diet.rev(p)),
            (ENVIRONMENT_ID, ScopeKey::Whole) => Some(self.env.rev()),
            _ => self.base.revision(scope),
        }
    }

    fn stock(&self, place: &Place, key: &ResKey) -> Option<i64> {
        self.base.stock(place, key)
    }

    fn room(&self, place: &Place, key: &ResKey) -> Option<i64> {
        self.base.room(place, key)
    }
}
