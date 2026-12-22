//! 实时权威服务独占模拟线程的状态定义与启动装配。

pub(super) use self::dim_slot::{qualify, split_qualified, Built};
pub(crate) use self::dim_slot::{DimHandle, Pubs};
pub(super) use self::refresh::refresh_publications;
use super::chat_hub::ChatHub;
pub(super) use super::dispatch::{handle_request, SimRequest};
use super::publish::{build_items, build_publications};
use super::service::AuthorityConfig;
use super::srv_cmd_parse::ServerWorldState;
use super::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use super::{grants::AuthorityGrants, packs::Resolved, pool::prepare_world, wildlife::Wildlife};
use crate::save_read::load_consistent_save;
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, SavedPacks, World, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_session::{Config as SessionConfig, PlayerId, Server as SessionServer};
use mw_world::{BlockId, BlockRegistry, ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use std::time::Instant;

pub(super) struct AuthorityState {
    pub(super) world: World,
    pub(super) wildlife: Wildlife,
    /// 选装玩法包宿主（农耕、畜牧、战斗）；计划里没有该包或未启用同名特性时为空。
    pub(super) farm: Option<super::farm::FarmServer>,
    pub(super) husbandry: Option<super::husbandry::HusbandryServer>,
    pub(super) combat: Option<super::combat::CombatServer>,
    pub(super) economy: Option<super::economy::EconomyServer>,
    pub(super) waypoints: Option<super::waypoints::WaypointsServer>,
    /// 工厂线宿主（机器、电力、物流、结构）；计划里没有机器包或方块表缺机器方块时为空。
    pub(super) factory: Option<super::factory::FactoryHost>,
    pub(super) spawn: Option<[i64; 3]>,
    resident: std::collections::VecDeque<ChunkPos>,
    pub(super) presence: super::presence::Players,
    pub(super) players: super::players::Players,
    /// 箱子、体征与死亡通知、饮食状态，由宿主独占。
    pub(super) chests: super::chests::ChestHost,
    pub(super) vitals: super::vitals::VitalsHost,
    pub(super) diets: super::diet::DietHost,
    pub(super) save_dir: std::path::PathBuf,
    pub(super) pack_history: SavedPacks,
    pub(super) sessions: SessionServer,
    /// 交接日志；测试宿主为空。
    pub(super) handoff: Option<super::handoff::HandoffLog>,
    pub(super) srv_sessions: SessionServer,
    pub(super) chat: ChatHub,
    pub(super) angling: super::fishing::Angling,
    pub(super) srv_world: ServerWorldState,
    blocks: Arc<NameTable>,
    pub(super) items: Arc<NameTable>,
    pub(super) block_table: Arc<super::block_table::BlockTable>,
    /// 宿主维护的每区块修订，每次地形改动加一，供客户端预期修订与操作核对。
    pub(super) chunk_revs: BTreeMap<[i32; 3], u64>,
    pub(super) block_names: Vec<String>,
    pub(super) grants: AuthorityGrants,
    pub(super) dims: Arc<crate::dimension::DimGate>,
    /// 当前换进状态里运行的维度；主维度的字段平时就在状态里。
    pub(super) cur_dim: mw_worldgen::dimension::DimensionId,
    parked: BTreeMap<mw_worldgen::dimension::DimensionId, dim_slot::DimSlot>,
    /// 额外维度定义里的出生点。
    dim_spawns: BTreeMap<mw_worldgen::dimension::DimensionId, [i64; 3]>,
    loaders: BTreeMap<mw_worldgen::dimension::DimensionId, Arc<super::service::loader::Loader>>,
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
    pub(super) circuit: super::circuit::CircuitHost,
    publish_dirty: BTreeSet<ChunkPos>,
    published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    pub(super) active_players: BTreeMap<PlayerId, u64>,
    pub(super) sleepers: BTreeMap<PlayerId, super::life_sleep::Sleeper>,
    last_terrain_rev: u64,
    last_drops_rev: u64,
    pub(super) next_scene_rev: u64,
    encoded_chunks: u64,
    drops_enabled: bool,
    pub(super) explicit_items: bool,
    pub(super) started: Instant,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
}

mod dim_build;
mod dim_slot;
mod mount;
mod refresh;
pub(super) use mount::Mount;

pub(super) fn build_state(
    cfg: AuthorityConfig,
    positions: BTreeSet<ChunkPos>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    ledger: Arc<mw_session::ReceiptLedger>,
    dims: Arc<crate::dimension::DimGate>,
) -> Result<Built> {
    let mut save = load_consistent_save(&cfg.save_dir, &positions, &cfg.publish)?;
    for def in save.dimensions.iter().filter(|d| !d.id.is_main()) {
        dims.declare(def.id.clone());
    }
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let packs = Resolved::open(&cfg, &save.meta, &mut store)?;
    super::pack_wire::prepare_blocks(&packs.plan, &mut save.blocks)?;
    let block_names = (0..save.blocks.len())
        .map(|i| {
            save.blocks
                .def(BlockId(i as u32))
                .map_or_else(String::new, |d| d.name.clone())
        })
        .collect::<Vec<_>>();
    let blocks = Arc::new(NameTable::from_registry(&save.blocks));
    let mut initial_chunks = BTreeMap::new();
    for pos in &positions {
        let chunk = save
            .chunks
            .remove(pos)
            .with_context(|| format!("chunk {pos:?} is not saved"))?;
        initial_chunks.insert(*pos, chunk);
    }
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let has_runtime = store.read_state("runtime-meta")?.is_some();
    let drops_enabled = !crate::save_read::is_drops_disabled(&save.meta, &cfg.publish);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), initial_chunks));
    if drops_enabled {
        let legacy = (!has_runtime)
            .then(|| store.read_state("drops"))
            .transpose()?
            .flatten();
        super::pack_wire::add_drops(&mut set, Some(&packs.plan), &blocks, legacy);
    }
    set.with_pack_plan(packs.plan.clone());
    let (budget, world_threads) = prepare_world(&mut set, &save.meta, cfg.thread_mode)?;
    let mut world = set
        .build(WorldConfig {
            tick_ms: cfg.tick_ms,
            threads: world_threads,
            ..Default::default()
        })
        .map_err(|e| anyhow!("authority world build {e:?}"))?;
    let mut sessions = SessionServer::with_ledger(SessionConfig::default(), Arc::clone(&ledger), 1);
    let mut srv_sessions =
        SessionServer::with_ledger(SessionConfig::default(), Arc::clone(&ledger), 1);
    if packs.load(&mut world, &mut store)? {
        if let Some(bytes) = store.read_state("authority-sessions")? {
            sessions =
                SessionServer::restore_in(SessionConfig::default(), &bytes, Arc::clone(&ledger), 1)
                    .map_err(|e| anyhow!("authority session restore {e:?}"))?;
        }
        if let Some(bytes) = store.read_state("authority-server-cmds")? {
            srv_sessions = SessionServer::restore_in(SessionConfig::default(), &bytes, ledger, 1)
                .map_err(|e| anyhow!("authority server command restore {e:?}"))?;
        }
    }
    let (item_reg, recipes) = super::pack_wire::catalog(&packs.plan, cfg.items.clone())?;
    // 容器域损坏则拒绝开服；旧存档没有该域则为空。
    let chests = super::chests::ChestHost::load(&mut store, item_reg.clone(), &save.meta)?
        .with_sim(recipes.clone(), world.now_ms());
    // 体征与饮食分片：损坏拒绝开服，缺失按新玩家默认（饮食用配置强度）。
    let vitals = super::vitals::VitalsHost::load(&mut store)?;
    let diets = super::diet::DietHost::load(&mut store, &item_reg, cfg.diet_level)?;
    let (hosts, block_table) = super::pack_wire::open(
        &packs.plan,
        &mut store,
        &item_reg,
        (&block_names, &save.blocks),
        save.meta.seed,
        world.now_ms(),
    )?;
    let wildlife = Wildlife::open_with(
        &mut store,
        save.meta.seed,
        world.now_ms(),
        &positions,
        cfg.wildlife,
        &super::pack_wire::actor_kinds(&packs.plan),
    )?;
    let circuit = super::circuit::CircuitHost::open(&mut store, &block_names)?;
    let combat = super::combat::open(
        &packs.plan,
        &mut store,
        (save.meta.seed, world.now_ms()),
        &wildlife,
        (&item_reg, &block_names),
    )?;
    let factory = super::factory::FactoryHost::for_plan(
        &packs.plan,
        &save.blocks,
        (save.meta.seed, world.now_ms()),
        &mut store,
    )?;
    let explicit_items = !save.item_names.is_empty();
    let items = Arc::new(build_items(&save.item_names, Some(&save.drops)));
    let terrain_snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    let drops_snap = if drops_enabled {
        world.snapshot_of::<DropsSnapshot>(DROPS_ID).map(|(_, s)| s)
    } else {
        None
    };
    if drops_snap.is_some_and(|s| s.drops != save.drops.drops) {
        return Err(anyhow!("conflicting drops domains"));
    }
    let (pubs, published_drops) = build_publications(
        &positions,
        (cfg.initial_revision, save.meta.seed),
        &terrain_snap.chunks,
        drops_snap,
        &blocks,
        &items,
        explicit_items,
    )?;
    *publications
        .write()
        .map_err(|_| anyhow!("publications unavailable"))? = pubs;
    let handoff = super::handoff::HandoffLog::open(&cfg.save_dir)?;
    let applied_upto = super::handoff::applied_upto(&mut store, &handoff)?;
    let regional = cfg.grants.regional();
    let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
    let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
    let mut state = {
        AuthorityState {
            world,
            wildlife,
            farm: hosts.farm,
            husbandry: hosts.husbandry,
            combat,
            economy: hosts.economy,
            waypoints: hosts.waypoints,
            factory,
            spawn: save.meta.spawn,
            resident: Default::default(),
            presence: Default::default(),
            players: super::players::Players::new(item_reg, recipes),
            chests,
            vitals,
            diets,
            save_dir: cfg.save_dir.clone(),
            pack_history: packs.history,
            handoff: Some(handoff),
            sessions,
            srv_sessions,
            chat: ChatHub::default(),
            angling: super::fishing::Angling::new(save.meta.seed),
            srv_world: ServerWorldState::default(),
            blocks,
            items,
            block_table,
            chunk_revs: BTreeMap::new(),
            block_names,
            grants: cfg.grants,
            dims: Arc::clone(&dims),
            cur_dim: mw_worldgen::dimension::DimensionId::main(),
            parked: BTreeMap::new(),
            dim_spawns: BTreeMap::new(),
            loaders: BTreeMap::new(),
            dirty_chunks: BTreeSet::new(),
            circuit,
            publish_dirty: BTreeSet::new(),
            published_drops,
            active_players: BTreeMap::new(),
            sleepers: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            next_scene_rev: cfg.initial_revision.saturating_add(1),
            encoded_chunks: 0,
            drops_enabled,
            explicit_items,
            started: Instant::now(),
            publications,
        }
    };
    let handles = dim_build::attach(
        &mut state,
        &save.dimensions,
        &cfg.save_dir,
        dim_build::Host {
            positions: &positions,
            regional,
            seed: save.meta.seed,
            wildlife: cfg.wildlife,
            policy: packs.runtime_policy,
        },
    )?;
    // 先重放交接日志，再开放入场。
    let replayed = super::handoff_replay::recover(&mut state, applied_upto)?;
    if replayed != Default::default() {
        // 重放改了世界与掉落，已构建的发布缓存要跟上，才不会向客户端提供崩溃前的场景。
        refresh_publications(&mut state)?;
        for dim in state.extra_dims() {
            state.in_dim(&dim, refresh_publications)??;
        }
        eprintln!("mw-network: journal replay {replayed:?}");
    }
    Ok((state, budget, packs.info, handles))
}

#[cfg(test)]
mod test_state;
