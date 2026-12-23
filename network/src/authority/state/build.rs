//! 开服装配：读一致的存档，恢复各玩法宿主，重放交接日志，再开放入场。

use super::{dim_build, refresh_publications, AuthorityState, Built};
use crate::authority::chat_hub::ChatHub;
use crate::authority::packs::Resolved;
use crate::authority::pool::prepare_world;
use crate::authority::publish::{build_items_with_catalog, build_publications};
use crate::authority::service::{loader::Loader, AuthorityConfig};
use crate::authority::srv_cmd_parse::ServerWorldState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::Wildlife;
use crate::save_read::load_consistent_save;
use crate::sync::Publication;
use anyhow::{anyhow, bail, Context, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_session::{Config as SessionConfig, Server as SessionServer};
use mw_world::{BlockId, BlockRegistry, ChunkPos, NameTable};
use mw_worldgen::versioning::{read_pin, DEFAULT_PRESET};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use std::time::Instant;

pub(in crate::authority) fn build_state(
    cfg: AuthorityConfig,
    positions: BTreeSet<ChunkPos>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    ledger: Arc<mw_session::ReceiptLedger>,
    dims: Arc<crate::dimension::DimGate>,
) -> Result<Built> {
    let mut save = load_consistent_save(&cfg.save_dir, &positions, &cfg.publish)?;
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let packs = Resolved::open(&cfg, &save.meta, &mut store)?;
    crate::authority::pack_wire::prepare_blocks(&packs.plan, &mut save.blocks)?;
    crate::authority::voyage::open_far(&mut save, &cfg);
    for def in save.dimensions.iter().filter(|d| !d.id.is_main()) {
        dims.declare(def.id.clone());
    }
    let block_names = (0..save.blocks.len())
        .map(|i| {
            save.blocks
                .def(BlockId(i as u32))
                .map_or_else(String::new, |d| d.name.clone())
        })
        .collect::<Vec<_>>();
    let blocks = Arc::new(NameTable::from_registry(&save.blocks));
    let mut initial_chunks = BTreeMap::new();
    let mut generator = None;
    for pos in &positions {
        let chunk = match save.chunks.remove(pos) {
            Some(chunk) => chunk,
            // 单机存档只写改过的区块，账号开服时出生点周围多半要现生成。
            None if cfg.grants.directory().is_some() => loader(&mut generator, &cfg.save_dir)?
                .load(*pos)
                .with_context(|| format!("generate spawn chunk {pos:?}"))?,
            None => bail!("chunk {pos:?} is not saved"),
        };
        initial_chunks.insert(*pos, chunk);
    }
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let has_runtime = store.read_state("runtime-meta")?.is_some();
    let drops_enabled = !crate::save_read::is_drops_disabled(&save.meta, &cfg.publish);
    let drop_field = crate::authority::drop_field::ServerDropField::default();
    let physics = Arc::new(crate::authority::pack_wire::physics_registry(&packs.plan)?);
    drop_field.set_names(block_names.clone());
    drop_field.set_physics(Arc::clone(&physics));
    let space_drops = crate::authority::drop_space::ServerSpaceDrops::default();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), initial_chunks));
    if drops_enabled {
        let legacy = (!has_runtime)
            .then(|| store.read_state("drops"))
            .transpose()?
            .flatten();
        crate::authority::pack_wire::add_drops_with_field(
            &mut set,
            Some(&packs.plan),
            &blocks,
            legacy,
            Arc::new(drop_field.clone()),
            Arc::new(space_drops.clone()),
        );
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
    let order = store.read_state(mw_items::ORDER_DOMAIN)?;
    let order = order.map_or(Ok(Vec::new()), |b| mw_items::decode_order(&b));
    let order = order.map_err(|e| anyhow!("item order {e:?}"))?;
    let (item_reg, recipes) =
        crate::authority::pack_wire::catalog(&packs.plan, cfg.items.clone(), &order)?;
    // 容器域损坏则拒绝开服；旧存档没有该域则为空。
    let chests =
        crate::authority::chests::ChestHost::load(&mut store, item_reg.clone(), &save.meta)?
            .with_sim(recipes.clone(), world.now_ms());
    // 体征与饮食分片：损坏拒绝开服，缺失按新玩家默认（饮食用配置强度）。
    let vitals = crate::authority::vitals::VitalsHost::load(&mut store)?;
    let diets = crate::authority::diet::DietHost::load(&mut store, &item_reg, cfg.diet_level)?;
    let (hosts, block_table) = crate::authority::pack_wire::open(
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
        &crate::authority::pack_wire::actor_kinds(&packs.plan),
    )?;
    let circuit = crate::authority::circuit::CircuitHost::open(&mut store, &block_names)?;
    let decks = crate::authority::decks::Decks::open(&mut store, &save.blocks)?;
    let voyage = crate::authority::voyage_ledger::VoyageHost::open(&mut store)?;
    let area = crate::authority::area::AreaLog::open(&mut store)?;
    let combat = crate::authority::combat::open(
        &packs.plan,
        &mut store,
        (save.meta.seed, world.now_ms()),
        &wildlife,
        (&item_reg, &block_names),
    )?;
    let factory = crate::authority::factory::FactoryHost::for_plan_ordered(
        &packs.plan,
        &save.blocks,
        (save.meta.seed, world.now_ms()),
        &order,
        &mut store,
    )?;
    let load_tickets = crate::authority::load_tickets::TicketHost::open(
        &mut store,
        save.meta.spawn,
        cfg.spawn_load_radius,
        cfg.grants.positions(),
    )?;
    let (items, explicit_items) =
        build_items_with_catalog(&save.item_names, Some(&save.drops), &item_reg);
    let items = Arc::new(items);
    let terrain_snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    drop_field.set_table(Arc::clone(&block_table));
    drop_field.sync(world.revision(TERRAIN_ID).unwrap_or(0), terrain_snap);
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
    let handoff = crate::authority::handoff::HandoffLog::open(&cfg.save_dir)?;
    let applied_upto = crate::authority::handoff::applied_upto(&mut store, &handoff)?;
    let regional = cfg.grants.regional();
    let initial_ms = world.now_ms();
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
            claims: hosts.claims,
            factory,
            spawn: save.meta.spawn,
            resident: Default::default(),
            last_in_window: Default::default(),
            force_loaded: Default::default(),
            presence: Default::default(),
            players: crate::authority::players::Players::new(item_reg, recipes),
            chests,
            vitals,
            diets,
            save_dir: cfg.save_dir.clone(),
            pack_history: packs.history,
            handoff: Some(handoff),
            sessions,
            srv_sessions,
            chat: ChatHub::default(),
            bells: Default::default(),
            area,
            sculpt: Default::default(),
            angling: crate::authority::fishing::Angling::new(
                save.meta.seed,
                read_pin(&save.meta.records).is_ok_and(|p| p.preset == DEFAULT_PRESET),
            ),
            srv_world: ServerWorldState::default(),
            blocks,
            items,
            block_table,
            physics,
            forces: crate::authority::forces::ForceHost::new(initial_ms),
            chunk_revs: BTreeMap::new(),
            block_names,
            grants: cfg.grants,
            dims: Arc::clone(&dims),
            cur_dim: mw_worldgen::dimension::DimensionId::main(),
            parked: BTreeMap::new(),
            dim_spawns: BTreeMap::new(),
            voyage,
            loaders: BTreeMap::new(),
            dirty_chunks: BTreeSet::new(),
            load_tickets,
            dwell: mw_world::DwellTracker::new(cfg.dwell_retain_ms),
            circuit,
            decks,
            drop_field,
            space_drops,
            publish_dirty: BTreeSet::new(),
            published_drops,
            published_beams: Default::default(),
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
            spawn_load_radius: cfg.spawn_load_radius,
        },
    )?;
    // 先重放交接日志，再开放入场。
    let replayed = crate::authority::handoff_replay::recover(&mut state, applied_upto)?;
    if replayed != Default::default() {
        // 重放改了世界与掉落，已构建的发布缓存要跟上，才不会向客户端提供崩溃前的场景。
        refresh_publications(&mut state)?;
        for dim in state.extra_dims() {
            state.in_dim(&dim, refresh_publications)??;
        }
        eprintln!("mw-network: journal replay {replayed:?}");
    }
    state.enable_loose_bodies()?;
    for dim in state.extra_dims() {
        state.in_dim(&dim, AuthorityState::enable_loose_bodies)??;
    }
    Ok((state, budget, packs.info, handles))
}

fn loader<'a>(slot: &'a mut Option<Loader>, dir: &std::path::Path) -> Result<&'a Loader> {
    if slot.is_none() {
        *slot = Some(Loader::open(dir.to_path_buf())?);
    }
    slot.as_ref().context("missing chunk loader")
}
