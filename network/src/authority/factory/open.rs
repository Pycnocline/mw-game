//! 工厂宿主的开服装配：按玩法包计划决定是否启用，并从存档恢复。

use super::{chunks, clock, domain, rehearsal, sites, FactoryHost};
use crate::authority::pack_wire::Tables;
use anyhow::{anyhow, Result};
use mw_factory_host::FactoryState;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_containers::FurnaceRules;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockRegistry, Registry, World};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

impl FactoryHost {
    /// 不带存档物品顺序的 [`Self::for_plan_ordered`]。
    #[cfg(test)]
    pub(in crate::authority) fn for_plan(
        plan: &mw_runtime::PackPlan,
        registry: &Registry,
        time: (i64, u64),
        store: &mut DirStore,
    ) -> Result<Option<Self>> {
        let tables = Tables::build(plan, &[])?;
        Self::for_plan_ordered(plan, registry, time, &tables, store)
    }

    /// 按装配计划开服：计划里没有机器包时为 `None`。`tables` 是这次开服建好的
    /// 物品与配方表，编号与玩家背包用的一致。
    pub(in crate::authority) fn for_plan_ordered(
        plan: &mw_runtime::PackPlan,
        registry: &Registry,
        (seed, now_ms): (i64, u64),
        tables: &Tables,
        store: &mut DirStore,
    ) -> Result<Option<Self>> {
        if !plan.contains("machine") {
            return Ok(None);
        }
        let rev = domain::load_rev(store)?;
        let saved_chunks = chunks::load(store)?;
        let clock = clock::load(store)?.unwrap_or(now_ms);
        let mut host = Self::open_checked(
            registry,
            tables.items.fresh(),
            &tables.recipes,
            seed,
            Some(store),
            clock,
        )?;
        if let Some(h) = host.as_mut() {
            h.origin.plan = plan.clone();
            h.open_vault(plan, registry, tables, store);
            h.rev = rev;
            h.resume = match saved_chunks {
                Some(list) => list,
                None => h.scan_saved(store),
            };
        }
        Ok(host)
    }

    /// 开服时装配；方块表缺少机器方块（旧存档、纯底座）时返回 `None`，服务端照常运行。
    #[cfg(test)]
    pub(in crate::authority) fn open(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: Option<&mut DirStore>,
        now_ms: u64,
    ) -> Option<Self> {
        Self::open_checked(registry, items, recipes, seed, store, now_ms).unwrap()
    }

    fn open_checked(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: Option<&mut DirStore>,
        now_ms: u64,
    ) -> Result<Option<Self>> {
        let mut store = store;
        let rules = FurnaceRules::new(&items, recipes);
        let (state, industrial_ms) =
            match FactoryState::open(registry, items, recipes, seed, store.as_deref_mut()) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("mw-network: 工厂线未装配：{e}");
                    return Ok(None);
                }
            };
        let mut state = state;
        sites::install(&mut state, registry);
        let mut host = Self {
            state,
            mirror: World::new(),
            seen: BTreeMap::new(),
            containers: Containers::new(registry, 64),
            last_ms: now_ms,
            rev: 0,
            pending: VecDeque::new(),
            adrift: Vec::new(),
            return_skip: 0,
            lost_fluids: 0,
            resume: Vec::new(),
            sync_chests: Default::default(),
            chests_seen: Default::default(),
            origin: rehearsal::Origin::new(registry, seed),
            vault: None,
            furnaces: Default::default(),
        };
        if let Some(block) = registry.lookup("base:furnace") {
            host.furnaces
                .install(&mut host.containers, block, Arc::new(rules));
        }
        if let Some(store) = store {
            host.load_returns(store)?;
            host.state
                .align(now_ms.max(industrial_ms), store)
                .map_err(|e| anyhow!("工厂状态对齐失败：{e}"))?;
        }
        Ok(Some(host))
    }
}
