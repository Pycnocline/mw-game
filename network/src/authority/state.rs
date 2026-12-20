//! 实时权威服务独占模拟线程的状态定义与启动装配。

pub(super) use self::refresh::refresh_publications;
use super::chat_hub::ChatHub;
pub(super) use super::dispatch::{handle_request, SimRequest};
use super::grants::AuthorityGrants;
use super::packs::{load_world_packs, resolve_plan};
use super::pool::prepare_world;
use super::publish::{build_items, build_publications};
use super::service::AuthorityConfig;
use super::srv_cmd_parse::ServerWorldState;
use super::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use crate::save_read::load_consistent_save;
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, PackRequirements, ThreadBudget, World, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_session::{Config as SessionConfig, PlayerId, Server as SessionServer};
use mw_world::{BlockId, BlockRegistry, ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use std::time::Instant;

pub(super) struct AuthorityState {
    pub(super) world: World,
    pub(super) sessions: SessionServer,
    pub(super) srv_sessions: SessionServer,
    pub(super) chat: ChatHub,
    pub(super) srv_world: ServerWorldState,
    blocks: Arc<NameTable>,
    items: Arc<NameTable>,
    pub(super) block_names: Vec<String>,
    pub(super) grants: AuthorityGrants,
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
    publish_dirty: BTreeSet<ChunkPos>,
    published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    pub(super) active_players: BTreeMap<PlayerId, u64>,
    last_terrain_rev: u64,
    last_drops_rev: u64,
    pub(super) next_scene_rev: u64,
    encoded_chunks: u64,
    drops_enabled: bool,
    explicit_items: bool,
    pub(super) started: Instant,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
}

impl AuthorityState {
    pub(super) fn mark_chunk_dirty(&mut self, pos: ChunkPos) {
        self.dirty_chunks.insert(pos);
        self.publish_dirty.insert(pos);
    }
}

mod refresh;

pub(super) fn build_state(
    cfg: AuthorityConfig,
    positions: BTreeSet<ChunkPos>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    ledger: Arc<mw_session::ReceiptLedger>,
) -> Result<(AuthorityState, ThreadBudget, PackRequirements)> {
    let (pack_plan, requirements) = resolve_plan(&cfg.packs)?;
    let mut save = load_consistent_save(&cfg.save_dir, &positions, &cfg.publish)?;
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
    let drops_enabled = !cfg.publish.disabled_modules.contains(DROPS_ID);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), initial_chunks));
    if drops_enabled {
        set.add(DropsModule);
    }
    set.with_pack_plan(pack_plan.clone());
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
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let (loaded_runtime, _dormant) = load_world_packs(
        &mut world,
        &mut store,
        &save.meta,
        &pack_plan,
        cfg.missing_pack_policy,
    )?;
    if loaded_runtime {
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
    let explicit_items = !save.item_names.is_empty();
    let items = Arc::new(build_items(&save.item_names, Some(&save.drops)));
    let terrain_snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    let drops_snap = drops_enabled
        .then(|| world.snapshot_of::<DropsSnapshot>(DROPS_ID).map(|(_, s)| s))
        .flatten();
    let (pubs, published_drops) = build_publications(
        &positions,
        cfg.initial_revision,
        &terrain_snap.chunks,
        drops_snap,
        &blocks,
        &items,
        explicit_items,
    )?;
    *publications
        .write()
        .map_err(|_| anyhow!("publications unavailable"))? = pubs;
    let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
    let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
    Ok((
        AuthorityState {
            world,
            sessions,
            srv_sessions,
            chat: ChatHub::default(),
            srv_world: ServerWorldState::default(),
            blocks,
            items,
            block_names,
            grants: cfg.grants,
            dirty_chunks: BTreeSet::new(),
            publish_dirty: BTreeSet::new(),
            published_drops,
            active_players: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            next_scene_rev: cfg.initial_revision.saturating_add(1),
            encoded_chunks: 0,
            drops_enabled,
            explicit_items,
            started: Instant::now(),
            publications,
        },
        budget,
        requirements,
    ))
}

#[cfg(test)]
impl AuthorityState {
    pub(super) fn for_test(
        world: World,
        blocks: Arc<NameTable>,
        items: Arc<NameTable>,
        publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
        published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    ) -> Self {
        let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
        let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
        Self {
            world,
            sessions: SessionServer::new(SessionConfig::default()),
            srv_sessions: SessionServer::new(SessionConfig::default()),
            chat: ChatHub::default(),
            srv_world: ServerWorldState::default(),
            blocks,
            items,
            block_names: Vec::new(),
            grants: AuthorityGrants::new(),
            dirty_chunks: BTreeSet::new(),
            publish_dirty: BTreeSet::new(),
            published_drops,
            active_players: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            next_scene_rev: 2,
            encoded_chunks: 0,
            drops_enabled: true,
            explicit_items: true,
            started: Instant::now(),
            publications,
        }
    }
}
