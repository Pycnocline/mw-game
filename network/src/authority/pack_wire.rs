//! 选装玩法包在服务端的统一装配：物品目录、方块表补登记、生物种类与各包宿主。
//! 每个包一行，调用方（`state`）不关心有哪些包、哪些特性开着。

use super::block_table::BlockTable;
use super::{farm, husbandry};
use anyhow::Result;
use mw_items::{Catalog, ItemRegistry, RecipeRegistry};
use mw_runtime::{ActorSpec, PackPlan, StateStore};
use mw_world::Registry;
use std::sync::Arc;

/// 玩家背包用的物品表与合成配方表：显式给定物品表时没有配方（合成一律拒绝，配方编号只对同一次构建的物品表有效）；
/// 否则在基础沙盒之后按计划追加各包物品与配方，没有任何包就是纯底座。
pub(super) fn catalog(
    plan: &PackPlan,
    given: Option<Arc<ItemRegistry>>,
) -> Result<(Arc<ItemRegistry>, Arc<RecipeRegistry>)> {
    if let Some(items) = given {
        return Ok((items, Arc::default()));
    }
    let (items, recipes) = build(plan)?;
    Ok((Arc::new(items), Arc::new(recipes)))
}

fn fill(plan: &PackPlan, catalog: &mut Catalog) -> Result<()> {
    mw_sandbox::append_items(catalog).map_err(|e| anyhow::anyhow!("sandbox items {e:?}"))?;
    mw_packs::builtin()
        .append_items(plan, catalog)
        .map_err(|e| anyhow::anyhow!("pack items {e:?}"))?;
    Ok(())
}

/// 按计划建一份物品与配方表：基础沙盒、各包物品，再接各包的后置物品（工业分片），旧编号不变。
/// 单机同样的追加顺序（见 `mw-play` 的 `registry_setup`），所以两边物品编号一致。
pub(super) fn build(plan: &PackPlan) -> Result<(ItemRegistry, RecipeRegistry)> {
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
    catalog
        .build()
        .map_err(|e| anyhow::anyhow!("pack catalog {e:?}"))
}

/// 计划里各包需要的方块补进存档方块表末尾，已有的保留原编号。
pub(super) fn prepare_blocks(plan: &PackPlan, blocks: &mut Registry) -> Result<()> {
    mw_packs::builtin()
        .ensure_blocks(plan, blocks)
        .map_err(|e| anyhow::anyhow!("pack blocks: {e}"))?;
    Ok(())
}

/// 选装玩法包需要在生物域登记的种类。
pub(super) fn actor_kinds(plan: &PackPlan) -> Vec<(&'static str, ActorSpec)> {
    mw_packs::builtin()
        .actor_kinds(plan)
        .into_iter()
        .map(|k| (k.kind, k.spec))
        .collect()
}

/// 各包的服务端宿主。
pub(super) struct Hosts {
    pub farm: Option<farm::FarmServer>,
    pub husbandry: Option<husbandry::HusbandryServer>,
    pub economy: Option<super::economy::EconomyServer>,
}

/// 装配各包宿主并建好方块规则表：宿主接线时把各包方块的破坏规格补进表里。
pub(super) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    items: &ItemRegistry,
    (block_names, blocks): (&[String], &Registry),
    seed: i64,
    now: u64,
) -> Result<(Hosts, Arc<BlockTable>)> {
    let (farm, mut table) = farm::open(plan, store, items, block_names, seed, now)?;
    let husbandry = husbandry::open(plan, store, items, block_names, &mut table, now)?;
    // 基础参考表不含玩法包的箱罐。按本局真实方块表补齐可放置和可破坏的规格。
    for name in block_names
        .iter()
        .filter(|n| mw_mod_containers::lock_slots(n).is_some())
    {
        let Some(id) = table.id(name) else { continue };
        if table.spec(id).is_some() {
            continue;
        }
        if let Some(spec) = mw_mod_terrain::break_spec_from(blocks, id, |b| {
            mw_sandbox::mapping::drop_for_block(items, b)
        }) {
            table.override_block(name, spec, true);
        }
    }
    let economy = super::economy::open(plan, store, seed)?;
    Ok((
        Hosts {
            farm,
            husbandry,
            economy,
        },
        Arc::new(table),
    ))
}
