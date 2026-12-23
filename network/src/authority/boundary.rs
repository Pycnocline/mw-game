//! 权威服务安全边界落盘：在模拟线程上取好这一刻的状态，写盘可以交给另一个线程。
//!
//! 分三步：[`stage`] 把各状态域编码进一个批次、拷下脏区块；[`Batch::write`] 编码区块并提交
//! 一代，不碰模拟状态；[`settle`] 按结果登记已存或恢复成待存。同步存档三步连着做，
//! 后台存档（见 [`super::boundary_bg`]）把中间一步放到写盘线程上。

use super::boundary_dims::{stage_extra_dims, DimStage};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::save_read::block_registry;
use anyhow::{anyhow, Context, Result};
use mw_runtime::World;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::Server as SessionServer;
use mw_world::{Chunk, ChunkPos};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

/// 取状态那一刻的脏区块拷贝。
pub(super) type Copies = Vec<(ChunkPos, Chunk)>;

/// 为了等世界通知送达，存档前最多多走几拍。
const SETTLE_TICKS: usize = 3;

/// 打开存档目录并在安全边界提交脏区块、会话账本与运行时系统域。
///
/// 还有世界通知没送达时先推进几拍再存（通知不进存档），所以暂停中存档也可能走一两拍。
pub(super) fn save_boundary(st: &mut AuthorityState, dir: &Path) -> Result<()> {
    super::boundary_bg::finish(st);
    for _ in 0..SETTLE_TICKS {
        if !awaiting(st) {
            break;
        }
        super::tick::tick(st)?;
    }
    let (batch, marks) = stage(st, dir)?;
    settle(st, marks, batch.write())
}

/// 任一维度还有要等送达的世界通知，这时存不了。
pub(super) fn awaiting(st: &mut AuthorityState) -> bool {
    let waits = |st: &mut AuthorityState| st.world.awaited_events() > 0;
    waits(st) || (st.extra_dims().iter()).any(|dim| st.in_dim(dim, waits).unwrap_or(false))
}

/// 已编码的状态域加区块拷贝，提交时不再需要模拟状态。
pub(super) struct Batch {
    store: DirStore,
    main: Arc<Copies>,
    dims: Vec<(String, Arc<Copies>)>,
}

impl Batch {
    /// 写出区块并提交成一代。失败时盘上仍是上一代。
    pub(super) fn write(mut self) -> Result<()> {
        for (slug, copies) in &self.dims {
            self.store.in_dimension(slug, |s| put_all(s, copies));
        }
        put_all(&mut self.store, &self.main);
        Ok(self.store.flush()?)
    }
}

fn put_all(store: &mut impl ChunkStore, copies: &Copies) {
    for (pos, chunk) in copies {
        store.put(*pos, chunk);
    }
}

/// 提交成功后要登记的内容。
pub(super) struct Marks {
    players: Vec<(mw_player_store::PlayerState, u64)>,
    vitals: Vec<(u64, u64)>,
    diets: Vec<(u64, u64)>,
    chests: Option<u64>,
    chunks: Arc<Copies>,
    dims: Vec<DimStage>,
}

/// 把此刻的状态编码进一个批次。失败时一切仍是待存。
pub(super) fn stage(st: &mut AuthorityState, dir: &Path) -> Result<(Batch, Marks)> {
    let res = stage_all(st, dir);
    if res.is_err() {
        roll_back(st);
    }
    res
}

fn stage_all(st: &mut AuthorityState, dir: &Path) -> Result<(Batch, Marks)> {
    st.note_positions();
    if let Some(web) = &st.srv_world.web {
        web.shared().save();
    }
    let names = st.block_names.iter().skip(1).map(String::as_str);
    let reg = block_registry(std::iter::once("base:air").chain(names))?;
    let mut store = DirStore::open(dir, &reg)?;
    store.begin_batch();
    let players = super::players_io::stage_players(st, &mut store)?;
    // 容器、体征、饮食分片与玩家分片、世界同一批次，只写有变化的。
    st.chests.catch_up_all(st.world.now_ms());
    let chests = st.chests.stage_save(&mut store)?;
    let vitals = st.vitals.stage_save(&mut store)?;
    let diets = st.diets.stage_save(&mut store)?;
    // 按编号记物品的域靠这张表换版不错位。
    let order = mw_items::encode_order(st.players.registry());
    store.write_state(mw_items::ORDER_DOMAIN, &order)?;
    super::packs::save(&mut store, &st.world, &st.pack_history)?;
    st.wildlife.save(&mut store)?;
    st.load_tickets.save(&mut store)?;
    st.circuit.save(&mut store)?;
    st.area.save(&mut store)?;
    st.decks.save(&mut store, &reg)?;
    st.voyage.save(&mut store)?;
    st.casting.save(&mut store)?;
    if let Some(farm) = &st.farm {
        farm.save(&mut store)?;
    }
    if let Some(husbandry) = &st.husbandry {
        husbandry.save(&mut store)?;
    }
    if let Some(combat) = &st.combat {
        combat.save(&mut store)?;
    }
    if let Some(economy) = &st.economy {
        economy.save(&mut store)?;
    }
    if let Some(waypoints) = &st.waypoints {
        waypoints.save(&mut store)?;
    }
    if let Some(claims) = &st.claims {
        claims.save(&mut store)?;
    }
    if let Some(factory) = &mut st.factory {
        factory.save(&mut store)?;
    }
    // 玩家分片与世界同一批次提交，所以本代已含日志里到当前最后一条为止的全部记录。
    if let Some(log) = &st.handoff {
        store.write_state(super::handoff::JOURNAL_DOMAIN, &log.state_bytes())?;
    }
    let dims = stage_extra_dims(st, &mut store, &reg)?;
    let srv = Some(&st.srv_sessions);
    let main = stage_world(&st.world, &st.sessions, srv, &st.dirty_chunks, &mut store)?;
    let main = Arc::new(main);
    let batch = Batch {
        store,
        main: Arc::clone(&main),
        dims: dims
            .iter()
            .map(|d| (d.dim.file_slug(), Arc::clone(&d.chunks)))
            .collect(),
    };
    let marks = Marks {
        players,
        vitals,
        diets,
        chests,
        chunks: main,
        dims,
    };
    Ok((batch, marks))
}

/// 按写盘结果收尾，并把结果原样交回。
pub(super) fn settle(st: &mut AuthorityState, marks: Marks, written: Result<()>) -> Result<()> {
    if written.is_err() {
        roll_back(st);
        return written;
    }
    st.players.mark_saved(&marks.players);
    st.vitals.mark_saved(&marks.vitals);
    st.diets.mark_saved(&marks.diets);
    for d in marks.dims {
        let _ = st.in_dim(&d.dim, |st| {
            settle_chunks(&st.world, &mut st.dirty_chunks, &d.chunks);
            if let Some(rev) = d.chests {
                st.chests.mark_saved(rev);
            }
        });
    }
    settle_chunks(&st.world, &mut st.dirty_chunks, &marks.chunks);
    if let Some(rev) = marks.chests {
        st.chests.mark_saved(rev);
    }
    Ok(())
}

/// 没写成：下次把可能漏掉的都重写一遍。脏区块和各修订本来就没动。
fn roll_back(st: &mut AuthorityState) {
    st.decks.save_failed();
    st.chests.save_failed();
    for dim in st.extra_dims() {
        let _ = st.in_dim(&dim, |st| {
            st.decks.save_failed();
            st.chests.save_failed();
        });
    }
}

/// 拷下 `dirty` 里仍驻留的区块。
pub(super) fn copy_dirty(world: &World, dirty: &BTreeSet<ChunkPos>) -> Result<Copies> {
    let chunks = resident(world)?;
    Ok(dirty
        .iter()
        .filter_map(|p| Some((*p, chunks.get(p)?.clone())))
        .collect())
}

/// 已写出的区块不再算脏；取拷贝之后又改过的留到下次，在那之前也不会被淘汰。
fn settle_chunks(world: &World, dirty: &mut BTreeSet<ChunkPos>, copies: &Copies) {
    let Ok(chunks) = resident(world) else { return };
    for (pos, saved) in copies {
        if chunks.get(pos).is_none_or(|now| now == saved) {
            dirty.remove(pos);
        }
    }
}

fn resident(world: &World) -> Result<&std::collections::BTreeMap<ChunkPos, Chunk>> {
    let snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    Ok(&snap.1.chunks)
}

/// 会话账本与运行时系统域写进批次，返回脏区块的拷贝。
fn stage_world<S: StateStore>(
    world: &World,
    sessions: &SessionServer,
    srv_sessions: Option<&SessionServer>,
    dirty: &BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<Copies> {
    let copies = copy_dirty(world, dirty)?;
    store.write_state("authority-sessions", &sessions.operations().to_bytes())?;
    if let Some(srv) = srv_sessions {
        store.write_state("authority-server-cmds", &srv.operations().to_bytes())?;
    }
    world
        .save_at_boundary(store)
        .map_err(|e| anyhow!("save_at_boundary {e:?}"))?;
    Ok(copies)
}

/// 在给定存储上走完三步，只含世界部分；仅在全部落盘成功后清空脏集。
#[cfg(test)]
pub(in crate::authority) fn save_boundary_with<S: ChunkStore + StateStore>(
    world: &World,
    sessions: &SessionServer,
    dirty_chunks: &mut BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<()> {
    let copies = stage_world(world, sessions, None, dirty_chunks, store)?;
    put_all(store, &copies);
    store.flush()?;
    settle_chunks(world, dirty_chunks, &copies);
    Ok(())
}

#[cfg(test)]
mod tests;
