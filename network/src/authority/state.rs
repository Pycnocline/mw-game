//! 实时权威服务独占模拟线程的状态构建、请求分发、发布刷新与边界落盘。

use self::refresh::refresh_publications;
use super::boundary::save_boundary;
use super::command::{AuthorityCommand, CommandReceipt};
use super::exec::execute_command;
use super::grants::AuthorityGrants;
use super::pool::prepare_world;
use super::publish::{build_items, build_publications};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
use super::service::AuthorityConfig;
use super::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use crate::save_read::load_consistent_save;
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, ThreadBudget, World, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_session::{Config as SessionConfig, OpId, PlayerId, Server as SessionServer};
use mw_world::{BlockId, BlockRegistry, ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, RwLock};
use std::time::Instant;
use tokio::sync::oneshot;

const ROSTER_TTL_MS: u64 = 15_000;

pub(super) struct AuthorityState {
    pub(super) world: World,
    pub(super) sessions: SessionServer,
    blocks: Arc<NameTable>,
    items: Arc<NameTable>,
    block_names: Vec<String>,
    pub(super) grants: AuthorityGrants,
    dirty_chunks: BTreeSet<ChunkPos>,
    publish_dirty: BTreeSet<ChunkPos>,
    published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    pub(super) active_players: BTreeMap<PlayerId, u64>,
    last_terrain_rev: u64,
    last_drops_rev: u64,
    next_scene_rev: u64,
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

pub(super) enum SimRequest {
    Tick(mpsc::Sender<Result<()>>),
    Command {
        ticket: [u8; 32],
        op: OpId,
        raw: Vec<u8>,
        cmd: AuthorityCommand,
        target: ChunkPos,
        reply: oneshot::Sender<Result<CommandReceipt>>,
    },
    Save(PathBuf, mpsc::Sender<Result<()>>),
    Placements(mpsc::Sender<Result<u64>>),
    Roster(mpsc::Sender<Result<RosterSnapshot>>),
    RosterQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<RosterSnapshot>>,
    },
}

pub(super) fn build_state(
    cfg: AuthorityConfig,
    positions: BTreeSet<ChunkPos>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    ledger: Arc<mw_session::ReceiptLedger>,
) -> Result<(AuthorityState, ThreadBudget)> {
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
    let (budget, world_threads) = prepare_world(&mut set, &save.meta, cfg.thread_mode)?;
    let mut world = set
        .build(WorldConfig {
            tick_ms: cfg.tick_ms,
            threads: world_threads,
            ..Default::default()
        })
        .map_err(|e| anyhow!("authority world build {e:?}"))?;
    let mut sessions = SessionServer::with_ledger(SessionConfig::default(), Arc::clone(&ledger), 1);
    if cfg.save_dir.join("state.runtime-meta.mws").try_exists()? {
        let mut store = DirStore::open(&cfg.save_dir, &save.blocks)?;
        world
            .load(&mut store)
            .map_err(|e| anyhow!("authority world load {e:?}"))?;
        if let Some(bytes) = store.read_state("authority-sessions")? {
            sessions = SessionServer::restore_in(SessionConfig::default(), &bytes, ledger, 1)
                .map_err(|e| anyhow!("authority session restore {e:?}"))?;
        }
    }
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
    ))
}

pub(super) fn handle_request(st: &mut AuthorityState, req: SimRequest) {
    match req {
        SimRequest::Tick(reply) => {
            let res = st
                .world
                .step()
                .map_err(|e| anyhow!("authority step {e:?}"))
                .and_then(|_| refresh_publications(st).map(|_| ()));
            let _ = reply.send(res);
        }
        SimRequest::Command {
            ticket,
            op,
            raw,
            cmd,
            target,
            reply,
        } => {
            let res = execute_command(st, &ticket, op, &raw, &cmd, target)
                .and_then(|r| refresh_publications(st).map(|_| r));
            let _ = reply.send(res);
        }
        SimRequest::Save(dir, reply) => {
            let res = save_boundary(
                &st.world,
                &st.sessions,
                &st.block_names,
                &mut st.dirty_chunks,
                &dir,
            );
            let _ = reply.send(res);
        }
        SimRequest::Placements(reply) => {
            let count = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map_or(0, |(_, s)| s.placements);
            let _ = reply.send(Ok(count));
        }
        SimRequest::Roster(reply) => {
            let _ = reply.send(Ok(roster_snapshot(st)));
        }
        SimRequest::RosterQuery { ticket, reply } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("roster access denied")
                .map(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    roster_snapshot(st)
                });
            let _ = reply.send(res);
        }
    }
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

fn roster_snapshot(st: &mut AuthorityState) -> RosterSnapshot {
    let now = st.started.elapsed().as_millis() as u64;
    st.active_players
        .retain(|_, last| now.saturating_sub(*last) <= ROSTER_TTL_MS);
    let players = st
        .active_players
        .keys()
        .copied()
        .take(MAX_ROSTER_PLAYERS)
        .collect();
    RosterSnapshot {
        revision: st.next_scene_rev.saturating_sub(1),
        players,
    }
}
