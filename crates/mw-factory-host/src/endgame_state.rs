//! 终局设备站点（收集器、储能塔、解析炉）的装配与读写档。

use crate::domains::{ENDGAME_SITE, RESOLVER, VAULT_TOWER};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{ResolverIds, ResolverSite};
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

impl FactoryState {
    /// 读回终局设备的三个域；读不出的跳过并打日志。
    pub(crate) fn load_endgame(&mut self, store: &mut dyn StateStore) {
        let mut read = |domain: &str, load: &mut dyn FnMut(&[u8]) -> Result<(), String>| match store
            .read_state(domain)
        {
            Ok(Some(bytes)) => {
                if let Err(e) = load(&bytes) {
                    eprintln!("存档里的 {domain} 读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的 {domain} 读取失败，已跳过：{e}"),
        };
        read(ENDGAME_SITE, &mut |b| self.endgame.load(b));
        read(VAULT_TOWER, &mut |b| self.vault_towers.load(b));
        read(RESOLVER, &mut |b| self.resolvers.load(b));
    }

    /// 写出终局设备的三个域，失败的记进 `failed`。
    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let factory = &self.industry.shop.factory;
        for (domain, bytes) in [
            (ENDGAME_SITE, self.endgame.save(factory)),
            (VAULT_TOWER, self.vault_towers.save(factory)),
            (RESOLVER, self.resolvers.save()),
        ] {
            if let Err(e) = store.write_state(domain, &bytes) {
                failed.push(format!("{domain}：{e}"));
            }
        }
    }
}
