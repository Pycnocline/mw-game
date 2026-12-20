//! 选装玩法包在服务端的统一装配：物品目录、方块表补登记、生物种类与各包宿主。
//! 每个包一行，调用方（`state`）不关心有哪些包、哪些特性开着。

use super::block_table::BlockTable;
use super::{combat, farm, husbandry};
use anyhow::Result;
use mw_items::{Catalog, ItemRegistry};
use mw_runtime::{ActorSpec, PackPlan, StateStore};
use mw_world::Registry;
use std::sync::Arc;

/// 玩家背包用的物品表：显式给定的优先；否则在基础沙盒之后按计划追加各包物品，
/// 没有任何包就是纯底座。
pub(super) fn items(
    plan: &PackPlan,
    given: Option<Arc<ItemRegistry>>,
) -> Result<Arc<ItemRegistry>> {
    if let Some(items) = given {
        return Ok(items);
    }
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow::anyhow!("sandbox items {e:?}"))?;
    let appended = [
        farm::append_items(plan, &mut catalog)?,
        husbandry::append_items(plan, &mut catalog)?,
        combat::append_items(plan, &mut catalog)?,
    ];
    if !appended.contains(&true) {
        let (items, _) =
            mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("builtin items {e:?}"))?;
        return Ok(Arc::new(items));
    }
    let (items, _) = catalog
        .build()
        .map_err(|e| anyhow::anyhow!("pack catalog {e:?}"))?;
    Ok(Arc::new(items))
}

/// 计划里各包需要的方块补进存档方块表末尾，已有的保留原编号。
pub(super) fn prepare_blocks(plan: &PackPlan, blocks: &mut Registry) -> Result<()> {
    farm::prepare_blocks(plan, blocks)?;
    husbandry::prepare_blocks(plan, blocks)
}

/// 选装玩法包需要在生物域登记的种类。
pub(super) fn actor_kinds(plan: &PackPlan) -> Vec<(&'static str, ActorSpec)> {
    let mut kinds = husbandry::actor_kinds(plan);
    kinds.extend(combat::kinds(plan));
    kinds
}

/// 各包的服务端宿主。
pub(super) struct Hosts {
    pub farm: Option<farm::FarmServer>,
    pub husbandry: Option<husbandry::HusbandryServer>,
}

/// 装配各包宿主并建好方块规则表：宿主接线时把各包方块的破坏规格补进表里。
pub(super) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    items: &ItemRegistry,
    block_names: &[String],
    seed: i64,
    now: u64,
) -> Result<(Hosts, Arc<BlockTable>)> {
    let (farm, mut table) = farm::open(plan, store, items, block_names, seed, now)?;
    let husbandry = husbandry::open(plan, store, items, block_names, &mut table, now)?;
    Ok((Hosts { farm, husbandry }, Arc::new(table)))
}
