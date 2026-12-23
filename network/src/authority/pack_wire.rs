//! 选装玩法包在服务端的统一装配：物品目录、方块表补登记、生物种类与各包宿主。
//! 每个包一行，调用方（`state`）不关心有哪些包、哪些特性开着。

use super::block_table::BlockTable;
use super::{farm, husbandry};
use anyhow::Result;
use mw_items::{Catalog, ItemRegistry, RecipeRegistry};
use mw_runtime::{ActorSpec, PackPlan, StateStore};
use mw_world::{BlockRegistry, Registry};
use std::sync::Arc;

/// 玩家背包用的物品表与合成配方表：显式给定物品表时没有配方（合成一律拒绝，配方编号只对同一次构建的物品表有效）；
/// 否则在基础沙盒之后按计划追加各包物品与配方，没有任何包就是纯底座。
pub(super) fn catalog(
    plan: &PackPlan,
    given: Option<Arc<ItemRegistry>>,
    order: &[String],
) -> Result<(Arc<ItemRegistry>, Arc<RecipeRegistry>)> {
    if let Some(items) = given {
        return Ok((items, Arc::default()));
    }
    let (items, recipes) = build_ordered(plan, order)?;
    Ok((Arc::new(items), Arc::new(recipes)))
}

/// 一次开服建好的物品与配方表。建一份要解析全部内容分片，各维度的工厂和库网都从这里取：
/// 配方只读，直接共用；物品表带各自的堆叠倍数和附加数据，用 [`ItemRegistry::fresh`] 另取一份。
pub(super) struct Tables {
    pub(super) items: Arc<ItemRegistry>,
    pub(super) recipes: Arc<RecipeRegistry>,
}

impl Tables {
    pub(super) fn build(plan: &PackPlan, order: &[String]) -> Result<Self> {
        let (items, recipes) = catalog(plan, None, order)?;
        Ok(Self { items, recipes })
    }

    /// 编号与 `given` 一致的完整一套：`given` 里的物品保留原编号，其余接在后面。
    pub(super) fn matching(plan: &PackPlan, given: &ItemRegistry) -> Result<Self> {
        let keys: Vec<String> = given.ids().map(|id| given.get(id).key.clone()).collect();
        Self::build(plan, &keys)
    }
}

fn fill(plan: &PackPlan, catalog: &mut Catalog) -> Result<()> {
    mw_sandbox::append_items(catalog).map_err(|e| anyhow::anyhow!("sandbox items {e:?}"))?;
    mw_packs::builtin()
        .append_items(plan, catalog)
        .map_err(|e| anyhow::anyhow!("pack items {e:?}"))?;
    Ok(())
}

/// 不带存档顺序的 [`build_ordered`]。
#[cfg(test)]
pub(super) fn build(plan: &PackPlan) -> Result<(ItemRegistry, RecipeRegistry)> {
    build_ordered(plan, &[])
}

/// 按计划建一份物品与配方表：基础沙盒、各包物品，再接各包的后置物品（工业分片），旧编号不变。
/// 单机同样的追加顺序（见 `mw-play` 的 `registry_setup`），所以两边物品编号一致。
/// `order` 是存档记下的物品键表（见 [`Catalog::build_ordered`]），没有时给空。
pub(super) fn build_ordered(
    plan: &PackPlan,
    order: &[String],
) -> Result<(ItemRegistry, RecipeRegistry)> {
    let mut catalog = Catalog::default();
    fill(plan, &mut catalog)?;
    let mut probe = Catalog::default();
    fill(plan, &mut probe)?;
    let known = probe
        .build()
        .map_err(|e| anyhow::anyhow!("pack catalog {e:?}"))?
        .0;
    mw_packs::builtin()
        .append_late_items(plan, &mut catalog, &known)
        .map_err(|e| anyhow::anyhow!("pack late items {e:?}"))?;
    // 远行物品用到工业材料，和单机一样接在工业分片物品之后。
    if plan.contains("machine") {
        mw_voyage::blocks::append_items(&mut catalog)
            .map_err(|e| anyhow::anyhow!("voyage items {e:?}"))?;
    }
    catalog
        .build_ordered(order)
        .map_err(|e| anyhow::anyhow!("pack catalog {e:?}"))
}

/// 计划里各包需要的方块补进存档方块表末尾，已有的保留原编号；再补回整机占的格子和朝向。
pub(super) fn prepare_blocks(plan: &PackPlan, blocks: &mut Registry) -> Result<()> {
    mw_packs::builtin()
        .ensure_blocks(plan, blocks)
        .map_err(|e| anyhow::anyhow!("pack blocks: {e}"))?;
    // 远行方块随工业包走，排在最后。
    if plan.contains("machine") && blocks.lookup(mw_voyage::capsule::CONSOLE).is_none() {
        mw_voyage::blocks::register_blocks(blocks).map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    super::block_table::learn_bodies(blocks)
}

/// 选装玩法包需要在生物域登记的种类。
pub(super) fn actor_kinds(plan: &PackPlan) -> Vec<(&'static str, ActorSpec)> {
    mw_packs::builtin()
        .actor_kinds(plan)
        .into_iter()
        .map(|k| (k.kind, k.spec))
        .collect()
}

/// 按装配计划生成与单机同源的冻结物理注册表。
pub fn physics_registry(plan: &PackPlan) -> Result<mw_physics::PhysicsRegistry> {
    mw_packs::builtin()
        .build_physics_registry(plan)
        .map_err(|e| anyhow::anyhow!("pack physics: {e}"))
}

/// 各包的服务端宿主。
pub(super) struct Hosts {
    pub farm: Option<farm::FarmServer>,
    pub husbandry: Option<husbandry::HusbandryServer>,
    pub economy: Option<super::economy::EconomyServer>,
    pub waypoints: Option<super::waypoints::WaypointsServer>,
    pub claims: Option<super::claims::ClaimsServer>,
}

/// 装配各包宿主并建好方块规则表：宿主接线时把各包方块的破坏规格补进表里。
pub(super) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    items: &ItemRegistry,
    (block_names, registry): (&[String], &Registry),
    seed: i64,
    now: u64,
) -> Result<(Hosts, Arc<BlockTable>)> {
    let (farm, mut table) = farm::open(plan, store, items, block_names, seed, now)?;
    let husbandry = husbandry::open(plan, store, items, block_names, &mut table, seed, now)?;
    if plan.contains("machine") && plan.contains("logistics") {
        let name = mw_factory_host::VACUUM_BLOCK;
        // 旧底座存档可以显式启用全包，但方块表没有工业/物流内容，沿用原有编号。
        if let Some(spec) = registry.lookup(name).and_then(|id| {
            mw_mod_terrain::break_spec_from(registry, id, |block| {
                mw_sandbox::mapping::drop_for_block(items, block)
            })
        }) {
            table.override_block(name, spec, true);
        }
    }
    // 基础参考表不含玩法包的箱罐。按本局真实方块表补齐可放置和可破坏的规格。
    for name in block_names
        .iter()
        .filter(|n| mw_mod_containers::lock_slots(n).is_some())
    {
        let Some(id) = table.id(name) else { continue };
        if table.spec(id).is_some() {
            continue;
        }
        if let Some(spec) = mw_mod_terrain::break_spec_from(registry, id, |b| {
            mw_sandbox::mapping::drop_for_block(items, b)
        }) {
            table.override_block(name, spec, true);
        }
    }
    table.learn_ring(registry, items);
    super::tool_use::add_specs(&mut table, block_names, registry, items);
    table.learn_packs(registry, items);
    if plan.contains("machine") {
        super::block_table::warm_packs();
    }
    let economy = super::economy::open(plan, store, seed)?;
    let waypoints = super::waypoints::open(plan, store)?;
    let claims = super::claims::open(plan, store)?;
    Ok((
        Hosts {
            farm,
            husbandry,
            economy,
            waypoints,
            claims,
        },
        Arc::new(table),
    ))
}

/// 统一用真实地形与附着空间解析器装配掉落物域；
/// 无论是否安装玩法包，物理步长、重力场、碰撞面和摩擦算法完全一致。
#[cfg(test)]
pub(super) fn add_drops(
    set: &mut mw_runtime::ModuleSet,
    plan: Option<&PackPlan>,
    names: &mw_world::NameTable,
    legacy: Option<Vec<u8>>,
) {
    let fixed = plan.is_some_and(|p| p.contains("machine") && p.contains("logistics"))
        && names
            .names()
            .iter()
            .any(|n| n == mw_factory_host::VACUUM_BLOCK);
    set.add(mw_mod_drops::HostDrops::new(fixed, legacy));
}

/// 同 [`add_drops`]，并接入实时真实地形场与附着空间解析器（禁止空世界回退到默认平面）。
pub(super) fn add_drops_with_field(
    set: &mut mw_runtime::ModuleSet,
    plan: Option<&PackPlan>,
    names: &mw_world::NameTable,
    legacy: Option<Vec<u8>>,
    field: Arc<dyn mw_mod_drops::Field + Send + Sync>,
    resolver: Arc<dyn mw_mod_drops::SpaceResolver>,
    sim_gate: mw_mod_drops::SimGate,
) {
    let fixed = plan.is_some_and(|p| p.contains("machine") && p.contains("logistics"))
        && names
            .names()
            .iter()
            .any(|n| n == mw_factory_host::VACUUM_BLOCK);
    set.add(
        mw_mod_drops::HostDrops::new(fixed, legacy)
            .with_field(field)
            .with_space_resolver(resolver)
            .with_sim_gate(sim_gate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_beside_a_given_list_keep_its_ids() {
        let ordered = mw_packs::builtin().manifests().into_iter().collect();
        let plan = PackPlan { ordered };
        // 和装配计划自己的顺序不同、只有一部分物品的表。
        let sandbox = |order: &[String]| {
            let mut some = Catalog::default();
            mw_sandbox::append_items(&mut some).unwrap();
            some.build_ordered(order).unwrap().0
        };
        let items = sandbox(&[]);
        let keys = items.ids().map(|id| items.get(id).key.clone());
        let mut order: Vec<String> = keys.collect();
        order.reverse();
        let given = sandbox(&order);

        let tables = Tables::matching(&plan, &given).unwrap();
        for id in given.ids() {
            assert_eq!(tables.items.get(id).key, given.get(id).key);
        }
        assert!(tables.items.ids().count() > given.ids().count());
    }
}
