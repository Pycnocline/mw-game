//! 工厂窗口操作用的视图：基础四域加工厂域。

use crate::base::BaseViews;
use crate::Lookup;
use mw_mod_factory::{FactoryRead, FACTORY_ID};
use mw_runtime::action::{Place, ResKey, Scope, ScopeKey};

/// 基础四域视图加工厂域视图。工厂视图借着宿主的工厂状态，所以不要求 `'static`，
/// 核对走 [`mw_mod_factory::check_in`]。
#[derive(Clone, Copy)]
pub struct FactoryViews<'a> {
    /// 基础四域视图。
    pub base: BaseViews<'a>,
    /// 工厂域视图。
    pub factory: &'a dyn FactoryRead,
    /// 机器在载具上时，它在基础视图那套坐标里的位置，触达和视线按它核对；在地上为空。
    pub seat: Option<[i32; 3]>,
}

impl Lookup for FactoryViews<'_> {
    fn revision(&self, scope: &Scope) -> Option<u64> {
        match (scope.domain, scope.key) {
            (FACTORY_ID, ScopeKey::Whole) => Some(self.factory.rev()),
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
