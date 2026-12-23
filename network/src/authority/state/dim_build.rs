//! 按存档清单里的额外维度记录建模拟实例，并用 `DimGate::mount` 挂载。

use super::dim_slot::{DimHandle, DimSlot};
use super::{AuthorityState, TerrainModule};
use crate::authority::chests::ChestHost;
use crate::authority::service::loader::Loader;
use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, Context, Result};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{DirStore, StateStore, WorldMeta};
use mw_world::ChunkPos;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, RwLock};

/// 建实例用的、不随维度变化的材料。
pub(super) struct Host<'a> {
    pub positions: &'a BTreeSet<ChunkPos>,
    pub regional: bool,
    pub seed: i64,
    pub wildlife: crate::authority::WildlifeLimits,
    pub policy: mw_runtime::MissingPackPolicy,
    pub spawn_load_radius: u8,
}

/// 给 `st` 装上清单里每个额外维度的实例。非区域模式没有按需加载，所以把授权名单里的区块
/// 一次装入；区域模式的区块随玩家兴趣按需载入。返回供服务层使用的发布缓存与区块来源。
pub(super) fn attach(
    st: &mut AuthorityState,
    defs: &[DimensionDef],
    dir: &Path,
    host: Host<'_>,
) -> Result<BTreeMap<DimensionId, DimHandle>> {
    let Host {
        positions,
        regional,
        ..
    } = host;
    let mut handles = BTreeMap::new();
    if regional {
        let main = Loader::open(dir.to_path_buf())?;
        st.loaders.insert(DimensionId::main(), Arc::new(main));
    }
    for def in defs.iter().filter(|d| !d.id.is_main()) {
        let slot = build_slot(st, def, dir, &host)?;
        let pubs = Arc::clone(&slot.publications);
        let loader = Arc::new(Loader::open_dim(dir.to_path_buf(), Some(def), regional)?);
        if let Some(spawn) = def.spawn {
            st.dim_spawns.insert(def.id.clone(), spawn);
        }
        st.parked.insert(def.id.clone(), slot);
        st.loaders.insert(def.id.clone(), Arc::clone(&loader));
        if !regional {
            for &pos in positions {
                st.in_dim(&def.id, |st| st.ensure_resident(pos))??;
            }
        }
        st.dims.mount(def.id.clone());
        handles.insert(def.id.clone(), DimHandle { pubs, loader });
    }
    if regional {
        // 区域模式的区块按需载入，崩溃或重启后要先把有工厂的区块登记回来。
        st.resume_factory_chunks()?;
        st.resume_ticket_chunks()?;
        for dim in st.extra_dims() {
            st.in_dim(&dim, |st| {
                st.resume_factory_chunks()?;
                st.resume_ticket_chunks()
            })??;
        }
    }
    Ok(handles)
}

fn build_slot(
    st: &AuthorityState,
    def: &DimensionDef,
    dir: &Path,
    host: &Host<'_>,
) -> Result<DimSlot> {
    let drop_field =
        crate::authority::drop_field::ServerDropField::with_table(Arc::clone(&st.block_table));
    let space_drops = crate::authority::drop_space::ServerSpaceDrops::default();
    let drop_sim_gate = mw_mod_drops::SimGate::new();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*st.blocks).clone(), BTreeMap::new()));
    // 玩法包与主维度同一份装配计划：每个维度的世界里各有一份玩法域状态。
    let plan = st.world.pack_plan().cloned();
    if st.drops_enabled {
        crate::authority::pack_wire::add_drops_with_field(
            &mut set,
            plan.as_ref(),
            &st.blocks,
            None,
            Arc::new(drop_field.clone()),
            Arc::new(space_drops.clone()),
            drop_sim_gate.clone(),
        );
    }
    if let Some(plan) = &plan {
        set.with_pack_plan(plan.clone());
    }
    let mut world = set
        .build(WorldConfig {
            tick_ms: st.world.tick_ms(),
            ..Default::default()
        })
        .map_err(|e| anyhow!("dimension {} world build {e:?}", def.id.as_str()))?;
    let reg = crate::save_read::block_registry(st.block_names.iter().map(String::as_str))?;
    let mut store = DirStore::open_readonly(dir, &reg)?;
    let slug = def.id.file_slug();
    let saved = store.in_dimension(&slug, |s| s.read_state("runtime-meta"))?;
    if saved.is_some() {
        store
            .in_dimension(&slug, |s| match &plan {
                Some(plan) => world.load_with_policy(s, plan, host.policy),
                None => world.load(s),
            })
            .map_err(|e| anyhow!("dimension {} world load {e:?}", def.id.as_str()))?;
    }
    // 生物、环境与物理也各维度一份：种子由世界种子与维度标识派生，区块随装入逐个登记。
    let wildlife = store.in_dimension(&slug, |s| {
        Wildlife::open(
            s,
            mw_worldgen::dimension::derive_seed(host.seed, &def.id),
            world.now_ms(),
            &BTreeSet::new(),
            host.wildlife,
        )
    })?;
    let circuit = store.in_dimension(&slug, |s| {
        crate::authority::circuit::CircuitHost::open(s, &st.block_names)
    })?;
    let decks = store.in_dimension(&slug, |s| crate::authority::decks::Decks::open(s, &reg))?;
    let load_tickets = store.in_dimension(&slug, |s| {
        crate::authority::load_tickets::TicketHost::open(s, def.spawn, host.spawn_load_radius, [])
    })?;
    // 容器在该维度的命名空间里读写；新维度没有旧版记录，不需要迁移元数据。
    let chests = store
        .in_dimension(&slug, |s| {
            ChestHost::load(s, Arc::clone(st.chests.items()), &WorldMeta::default())
        })?
        .with_sim(st.players.recipes.clone(), world.now_ms());
    // 工厂线在该维度的命名空间里读写，种子与生物同一派生；计划里没有机器包则没有。
    let reg_items = st.players.registry();
    let order: Vec<String> = reg_items
        .ids()
        .map(|id| reg_items.get(id).key.clone())
        .collect();
    let factory = match &plan {
        Some(plan) => store.in_dimension(&slug, |s| {
            crate::authority::factory::FactoryHost::for_plan_ordered(
                plan,
                &reg,
                (
                    mw_worldgen::dimension::derive_seed(host.seed, &def.id),
                    world.now_ms(),
                ),
                &order,
                s,
            )
        })?,
        None => None,
    };
    let mut slot = DimSlot::new(
        world,
        Arc::new(RwLock::new(BTreeMap::new())),
        chests,
        wildlife,
        (circuit, decks, load_tickets),
        factory,
        (drop_field, space_drops),
    );
    slot.drop_sim_gate = drop_sim_gate;
    Ok(slot)
}

/// 按需打开区块生成加载器；自 `build.rs` 拆出以控制单文件规模。
pub(super) fn loader<'a>(
    slot: &'a mut Option<Loader>,
    dir: &std::path::Path,
) -> Result<&'a Loader> {
    if slot.is_none() {
        *slot = Some(Loader::open(dir.to_path_buf())?);
    }
    slot.as_ref().context("missing chunk loader")
}
