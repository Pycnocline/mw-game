//! 终局设备站点（收集器、储能塔、解析炉）的装配与读写档。

use crate::domains::{
    load_domain, BULK_DRILL, BULK_FURNACE, CATALYST_FORGE, ENDGAME_SITE, PRESS_LINE, RESOLVER,
    RIGS, STAR_FORGE, VAULT_TOWER,
};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{
    CatalystIds, CatalystSite, DrillSite, EndgameView, Node, ResolverIds, ResolverSite,
    StarForgeIds, StarForgeSite, Vein,
};
use mw_save::StateStore;
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::ores::ScatteredDeposits;
use mw_worldgen::palette::{Palette, ORE_NAMES};
use std::collections::BTreeMap;

/// 解析出宿主编号，把解析炉客户端装进工厂。
pub(crate) fn install_resolvers(industry: &mut Industry, registry: &Registry) -> ResolverSite {
    let ids = ResolverIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    ResolverSite::install(&mut industry.shop.factory, registry, ids)
}

/// 解析出宿主编号，把催化熔炉客户端装进工厂。
pub(crate) fn install_catalyst_forges(
    industry: &mut Industry,
    registry: &Registry,
) -> CatalystSite {
    let ids = CatalystIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    CatalystSite::install(&mut industry.shop.factory, registry, ids)
}

/// 与 `ORE_NAMES` 同序的矿石掉落物品名。
const ORE_ITEMS: [&str; 8] = [
    "iron_ore",
    "copper_ore",
    "coal",
    "tin_ore",
    "zinc_ore",
    "nickel_ore",
    "ore_sulfur",
    "quartz",
];

/// 宿主方块表里各矿根的成分：按默认矿床表的方块名对回本表的编号。
fn veins(industry: &Industry, registry: &Registry) -> BTreeMap<BlockId, Vein> {
    let mut probe = Registry::new();
    let Ok(palette) = Palette::register(&mut probe) else {
        return BTreeMap::new();
    };
    let here = |id: BlockId| registry.lookup(&probe.def(id)?.name);
    let item = |ore: BlockId| {
        let at = palette.ore.iter().position(|&b| b == ore)?;
        debug_assert_eq!(ORE_NAMES.len(), ORE_ITEMS.len());
        industry.items().id(ORE_ITEMS[at]).map(|i| i.0)
    };
    ScatteredDeposits::native_default(&palette)
        .kinds
        .iter()
        .filter_map(|k| {
            let parts = std::iter::once(k.main)
                .chain(k.companions.iter().copied())
                .chain(k.trace);
            let vein: Vein = parts.filter_map(|(b, w)| Some((item(b)?, w))).collect();
            Some((here(k.root)?, vein))
        })
        .collect()
}

/// 把批量钻机客户端装进工厂。
pub(crate) fn install_drills(industry: &mut Industry, registry: &Registry) -> DrillSite {
    let veins = veins(industry, registry);
    DrillSite::install(&mut industry.shop.factory, registry, veins)
}

/// 解析出宿主编号，把恒星熔炉客户端装进工厂。
pub(crate) fn install_star_forges(industry: &mut Industry, registry: &Registry) -> StarForgeSite {
    let ids = StarForgeIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    StarForgeSite::install(&mut industry.shop.factory, registry, ids)
}

impl FactoryState {
    /// `p` 处成形的储能塔或解析炉的读数。
    pub fn endgame_view(&self, p: BlockPos) -> Option<EndgameView> {
        let factory = &self.industry.shop.factory;
        (self
            .vault_towers
            .reading(factory, p)
            .map(EndgameView::Tower))
        .or_else(|| {
            self.resolvers
                .reading(factory, p)
                .map(EndgameView::Resolver)
        })
        .or_else(|| self.catalyst_forges.reading(p).map(EndgameView::Catalyst))
    }

    /// 读回终局设备的各个域；读不出的跳过并打日志。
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
        load_domain(store, CATALYST_FORGE, "催化熔炉状态", |b| {
            self.catalyst_forges.load(b)
        });
        load_domain(store, BULK_DRILL, "批量钻机状态", |b| {
            self.drills.load(b)
        });
        load_domain(store, BULK_FURNACE, "并行熔炉状态", |b| {
            self.bulk_furnaces.load(b)
        });
        self.bulk_furnaces.relink(&mut self.industry.shop.factory);
        load_domain(store, PRESS_LINE, "压板线状态", |b| {
            self.press_lines.load(b)
        });
        self.press_lines.relink(&mut self.industry.shop.factory);
        load_domain(store, RIGS, "组件机器状态", |b| {
            self.rigs.load(&mut self.industry.shop.factory, b)
        });
        load_domain(store, STAR_FORGE, "恒星熔炉状态", |b| {
            self.star_forges.load(b)
        });
    }

    /// 写出终局设备的各个域，失败的记进 `failed`。
    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let factory = &self.industry.shop.factory;
        for (domain, bytes) in [
            (ENDGAME_SITE, self.endgame.save(factory)),
            (VAULT_TOWER, self.vault_towers.save(factory)),
            (RESOLVER, self.resolvers.save()),
            (CATALYST_FORGE, self.catalyst_forges.save()),
            (BULK_DRILL, self.drills.save(factory)),
            (STAR_FORGE, self.star_forges.save()),
            (BULK_FURNACE, self.bulk_furnaces.save()),
            (PRESS_LINE, self.press_lines.save()),
            (RIGS, self.rigs.save()),
        ] {
            if let Err(e) = store.write_state(domain, &bytes) {
                failed.push(format!("{domain}：{e}"));
            }
        }
    }
}
/// 终局页面按钮键的前缀；后面接节点键。
const NODE: &str = "catalyst_node_";

fn node(key: &str) -> Option<Node> {
    let (_, name) = key.strip_prefix(NODE)?.split_once(':')?;
    Node::ALL.into_iter().find(|n| n.key() == name)
}

impl FactoryState {
    /// 终局设备页面上的按钮；不是这类按钮或那里按不了时返回假。
    pub fn press_endgame(&mut self, p: BlockPos, key: &str) -> bool {
        node(key).is_some_and(|n| self.catalyst_forges.toggle_node(p, n))
    }

    /// 那里有没有这个按钮：终局设备或站点。
    pub(crate) fn site_pressable(&self, p: BlockPos, key: &str) -> bool {
        if let Some(n) = node(key) {
            return self
                .catalyst_forges
                .reading(p)
                .is_some_and(|r| r.can_toggle(n));
        }
        self.sites.as_ref().is_some_and(|s| s.pressable(p, key))
    }

    pub(crate) fn press_site(&mut self, p: BlockPos, key: &str) -> Result<(), String> {
        if self.press_endgame(p, key) {
            return Ok(());
        }
        let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
        sites.press(p, key)
    }
}
