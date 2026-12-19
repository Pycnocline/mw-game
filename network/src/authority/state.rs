//! 实时权威服务独占模拟线程的状态构建、请求分发、发布刷新与边界落盘。

use super::command::{AuthorityCommand, CommandReceipt};
use super::exec::execute_command;
use super::grants::AuthorityGrants;
use super::pool::prepare_world;
use super::publish::{build_items, build_publications, group_drops};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
use super::service::AuthorityConfig;
use super::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use crate::save_read::{block_registry, load_consistent_save};
use crate::sync::{Publication, Scene};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, ThreadBudget, World, WorldConfig};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::{Config as SessionConfig, OpId, PlayerId, Server as SessionServer};
use mw_world::{BlockId, BlockRegistry, ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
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
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
    pub(super) active_players: BTreeMap<PlayerId, u64>,
    last_terrain_rev: u64,
    last_drops_rev: u64,
    next_scene_rev: u64,
    drops_enabled: bool,
    explicit_items: bool,
    pub(super) started: Instant,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Publication>>>,
}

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
    publications: Arc<RwLock<BTreeMap<ChunkPos, Publication>>>,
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
    let mut sessions = SessionServer::new(SessionConfig::default());
    if cfg.save_dir.join("state.runtime-meta.mws").try_exists()? {
        let mut store = DirStore::open(&cfg.save_dir, &save.blocks)?;
        world
            .load(&mut store)
            .map_err(|e| anyhow!("authority world load {e:?}"))?;
        if let Some(bytes) = store.read_state("authority-sessions")? {
            sessions = SessionServer::restore(SessionConfig::default(), &bytes)
                .map_err(|e| anyhow!("authority session restore {e:?}"))?;
        }
    }
    let explicit_items = !save.item_names.is_empty();
    let items = Arc::new(build_items(&save.item_names, &save.drops));
    let terrain_snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    let drops_snap = if drops_enabled {
        world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    } else {
        DropsSnapshot::default()
    };
    let pubs = build_publications(
        &positions,
        cfg.initial_revision,
        &terrain_snap.chunks,
        &drops_snap,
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
            active_players: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            next_scene_rev: cfg.initial_revision.saturating_add(1),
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
                .and_then(|_| refresh_publications(st));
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
            let _ = reply.send(save_boundary(st, &dir));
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

fn save_boundary(st: &mut AuthorityState, dir: &Path) -> Result<()> {
    let names = st.block_names.iter().skip(1).map(String::as_str);
    let reg = block_registry(std::iter::once("base:air").chain(names))?;
    let mut store = DirStore::open(dir, &reg)?;
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1
        .clone();
    for pos in std::mem::take(&mut st.dirty_chunks) {
        if let Some(chunk) = snap.chunks.get(&pos) {
            store.put(pos, chunk);
        }
    }
    store.flush()?;
    store.write_state("authority-sessions", &st.sessions.operations().to_bytes())?;
    st.world
        .save_at_boundary(&mut store)
        .map_err(|e| anyhow!("save_at_boundary {e:?}"))
}

fn refresh_publications(st: &mut AuthorityState) -> Result<()> {
    let cur_terrain = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let cur_drops = st.world.revision(DROPS_ID).unwrap_or(0);
    if cur_terrain == st.last_terrain_rev && cur_drops == st.last_drops_rev {
        return Ok(());
    }
    let rev = st.next_scene_rev;
    st.next_scene_rev = rev.checked_add(1).context("scene revision overflow")?;
    let terrain = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    let drops = if st.drops_enabled {
        st.world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    } else {
        DropsSnapshot::default()
    };
    let mut by_chunk = group_drops(&drops, &st.items, st.explicit_items)?;
    let mut pubs = st
        .publications
        .write()
        .map_err(|_| anyhow!("publications unavailable"))?;
    for (&pos, chunk) in &terrain.chunks {
        let scene = Scene {
            pos,
            revision: rev,
            chunk: chunk.clone(),
            entities: by_chunk.remove(&pos).unwrap_or_default(),
        };
        if let Some(pub_) = pubs.get_mut(&pos) {
            pub_.advance_with_tables(scene, st.blocks.clone(), st.items.clone())?;
        } else {
            pubs.insert(
                pos,
                Publication::new_with_items(scene, st.blocks.clone(), st.items.clone())?,
            );
        }
    }
    st.last_terrain_rev = cur_terrain;
    st.last_drops_rev = cur_drops;
    Ok(())
}
