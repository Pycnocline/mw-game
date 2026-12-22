//! 终局设备站点（收集器、储能塔、解析炉）的装配与读写档。

use crate::domains::{load_domain, ENDGAME_SITE, RESOLVER, STAR_FORGE, VAULT_TOWER};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{ResolverIds, ResolverSite, StarForgeIds, StarForgeSite};
use mw_save::StateStore;
use mw_world::Registry;

/// 解析出宿主编号，把解析炉客户端装进工厂。
pub(crate) fn install_resolvers(industry: &mut Industry, registry: &Registry) -> ResolverSite {
    let ids = ResolverIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    ResolverSite::install(&mut industry.shop.factory, registry, ids)
}

/// 解析出宿主编号，把恒星熔炉客户端装进工厂。
pub(crate) fn install_star_forges(industry: &mut Industry, registry: &Registry) -> StarForgeSite {
    let ids = StarForgeIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    StarForgeSite::install(&mut industry.shop.factory, registry, ids)
}

impl FactoryState {
    /// 读回终局设备的三个域；读不出的跳过并打日志。
    pub(crate) fn load_endgame(&mut self, store: &mut dyn StateStore) {
        load_domain(store, ENDGAME_SITE, "终局设备状态", |b| {
            self.endgame.load(b)
        });
        load_domain(store, VAULT_TOWER, "储能塔状态", |b| {
            self.vault_towers.load(b)
        });
        load_domain(store, RESOLVER, "解析炉状态", |b| {
            self.resolvers.load(b)
        });
        load_domain(store, STAR_FORGE, "恒星熔炉状态", |b| {
            self.star_forges.load(b)
        });
    }

    /// 写出终局设备的三个域，失败的记进 `failed`。
    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let factory = &self.industry.shop.factory;
        for (domain, bytes) in [
            (ENDGAME_SITE, self.endgame.save(factory)),
            (VAULT_TOWER, self.vault_towers.save(factory)),
            (RESOLVER, self.resolvers.save()),
            (STAR_FORGE, self.star_forges.save()),
        ] {
            if let Err(e) = store.write_state(domain, &bytes) {
                failed.push(format!("{domain}：{e}"));
            }
        }
    }
}
