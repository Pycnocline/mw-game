//! 权威服务安全边界落盘辅助函数。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::save_read::block_registry;
use anyhow::{anyhow, Context, Result};
use mw_runtime::World;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::Server as SessionServer;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::path::Path;

/// 打开存档目录并在安全边界提交脏区块、会话账本与运行时系统域。
pub(super) fn save_boundary(st: &mut AuthorityState, dir: &Path) -> Result<()> {
    st.note_positions();
    if let Some(web) = &st.srv_world.web {
        web.shared().save();
    }
    let names = st.block_names.iter().skip(1).map(String::as_str);
    let reg = block_registry(std::iter::once("base:air").chain(names))?;
    let mut store = DirStore::open(dir, &reg)?;
    store.begin_batch();
    let mut staged = Vec::new();
    let mut chest_rev = None;
    let mut dim_revs = Vec::new();
    let mut vitals_saved = Vec::new();
    let mut diet_saved = Vec::new();
    let res = super::players_io::stage_players(st, &mut store)
        .map(|s| staged = s)
        .and_then(|()| {
            // 容器、体征、饮食分片与玩家分片、世界同一批次，只写有变化的。
            st.chests.catch_up_all(st.world.now_ms());
            chest_rev = st.chests.stage_save(&mut store)?;
            vitals_saved = st.vitals.stage_save(&mut store)?;
            diet_saved = st.diets.stage_save(&mut store)?;
            Ok(())
        })
        .and_then(|()| {
            // 按编号记物品的域靠这张表换版不错位。
            let order = mw_items::encode_order(st.players.registry());
            Ok(store.write_state(mw_items::ORDER_DOMAIN, &order)?)
        })
        .and_then(|()| super::packs::save(&mut store, &st.world, &st.pack_history))
        .and_then(|()| st.wildlife.save(&mut store))
        .and_then(|()| st.load_tickets.save(&mut store))
        .and_then(|()| st.circuit.save(&mut store))
        .and_then(|()| st.area.save(&mut store))
        .and_then(|()| st.decks.save(&mut store, &reg))
        .and_then(|()| st.voyage.save(&mut store))
        .and_then(|()| st.farm.as_ref().map_or(Ok(()), |f| f.save(&mut store)))
        .and_then(|()| st.husbandry.as_ref().map_or(Ok(()), |h| h.save(&mut store)))
        .and_then(|()| st.combat.as_ref().map_or(Ok(()), |c| c.save(&mut store)))
        .and_then(|()| st.economy.as_ref().map_or(Ok(()), |e| e.save(&mut store)))
        .and_then(|()| st.waypoints.as_ref().map_or(Ok(()), |w| w.save(&mut store)))
        .and_then(|()| st.claims.as_ref().map_or(Ok(()), |c| c.save(&mut store)))
        .and_then(|()| st.factory.as_mut().map_or(Ok(()), |f| f.save(&mut store)))
        .and_then(|()| {
            // 玩家分片与世界同一批次提交，所以本代已含日志里到当前最后一条为止的全部记录。
            if let Some(log) = &st.handoff {
                store.write_state(super::handoff::JOURNAL_DOMAIN, &log.state_bytes())?;
            }
            dim_revs = super::boundary_dims::save_extra_dims(st, &mut store, &reg)?;
            save_boundary_with_srv(
                &st.world,
                &st.sessions,
                Some(&st.srv_sessions),
                &mut st.dirty_chunks,
                &mut store,
            )
        });
    if res.is_err() {
        store.abort_batch();
        st.decks.save_failed();
        for dim in st.extra_dims() {
            let _ = st.in_dim(&dim, |st| st.decks.save_failed());
        }
    } else {
        st.players.mark_saved(&staged);
        st.vitals.mark_saved(&vitals_saved);
        st.diets.mark_saved(&diet_saved);
        for (dim, rev) in dim_revs {
            let _ = st.in_dim(&dim, |st| {
                st.dirty_chunks.clear();
                if let Some(rev) = rev {
                    st.chests.mark_saved(rev);
                }
            });
        }
        if let Some(rev) = chest_rev {
            st.chests.mark_saved(rev);
        }
    }
    res
}

/// 在给定存储上提交脏区块、会话账本与运行时系统域；仅在全部落盘成功后清空脏集。
#[cfg(test)]
pub(in crate::authority) fn save_boundary_with<S: ChunkStore + StateStore>(
    world: &World,
    sessions: &SessionServer,
    dirty_chunks: &mut BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<()> {
    save_boundary_with_srv(world, sessions, None, dirty_chunks, store)
}

fn save_boundary_with_srv<S: ChunkStore + StateStore>(
    world: &World,
    sessions: &SessionServer,
    srv_sessions: Option<&SessionServer>,
    dirty_chunks: &mut BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<()> {
    let snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    for &pos in dirty_chunks.iter() {
        if let Some(chunk) = snap.chunks.get(&pos) {
            store.put(pos, chunk);
        }
    }
    store.write_state("authority-sessions", &sessions.operations().to_bytes())?;
    if let Some(srv) = srv_sessions {
        store.write_state("authority-server-cmds", &srv.operations().to_bytes())?;
    }
    world
        .save_at_boundary(store)
        .map_err(|e| anyhow!("save_at_boundary {e:?}"))?;
    store.flush()?;
    dirty_chunks.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::terrain::TerrainModule;
    use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
    use mw_save::SaveError;
    use mw_session::Config as SessionConfig;
    use mw_world::{BlockId, Chunk, LocalPos, NameTable};
    use std::collections::BTreeMap;

    struct FakeStore {
        chunks: BTreeMap<ChunkPos, Chunk>,
        states: BTreeMap<String, Vec<u8>>,
        fail_flush: bool,
        fail_write_state: Option<String>,
    }

    impl FakeStore {
        fn new() -> Self {
            Self {
                chunks: BTreeMap::new(),
                states: BTreeMap::new(),
                fail_flush: false,
                fail_write_state: None,
            }
        }
    }

    impl ChunkStore for FakeStore {
        fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
            Ok(self.chunks.get(&pos).cloned())
        }

        fn put(&mut self, pos: ChunkPos, chunk: &Chunk) {
            self.chunks.insert(pos, chunk.clone());
        }

        fn flush(&mut self) -> Result<(), SaveError> {
            if self.fail_flush {
                Err(SaveError::Io(std::io::Error::other(
                    "simulated flush failure",
                )))
            } else {
                Ok(())
            }
        }
    }

    impl StateStore for FakeStore {
        fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
            Ok(self.states.get(domain).cloned())
        }

        fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
            if self.fail_write_state.as_deref() == Some(domain) {
                return Err(SaveError::Io(std::io::Error::other(
                    "simulated state failure",
                )));
            }
            self.states.insert(domain.to_owned(), bytes.to_vec());
            Ok(())
        }
    }

    fn build_world(positions: &[ChunkPos]) -> World {
        let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
        let chunks = positions.iter().map(|&p| (p, Chunk::default())).collect();
        let mut set = ModuleSet::new();
        set.add(TerrainModule::new(names, chunks));
        set.build(WorldConfig::default()).unwrap()
    }

    fn place(world: &mut World, x: i32, y: i32, z: i32, op: u64) {
        let expected_revision = world.revision(TERRAIN_ID).unwrap();
        world
            .submit(RawCmd {
                target: TERRAIN_ID.into(),
                player: 1,
                op,
                expected_revision,
                payload: format!("place {x} {y} {z} base:stone").into_bytes(),
            })
            .unwrap();
    }

    #[test]
    fn failed_flush_or_boundary_save_keeps_dirty_chunks() {
        let p0 = ChunkPos::new(0, 0, 0);
        let mut world = build_world(&[p0]);
        place(&mut world, 1, 2, 3, 1);
        let sessions = SessionServer::new(SessionConfig::default());
        let mut dirty = BTreeSet::from([p0]);

        let mut store = FakeStore::new();
        store.fail_flush = true;
        assert!(save_boundary_with(&world, &sessions, &mut dirty, &mut store).is_err());
        assert_eq!(dirty, BTreeSet::from([p0]));

        store.fail_flush = false;
        store.fail_write_state = Some("authority-sessions".to_owned());
        assert!(save_boundary_with(&world, &sessions, &mut dirty, &mut store).is_err());
        assert_eq!(dirty, BTreeSet::from([p0]));

        store.fail_write_state = None;
        // 投递一条未消费事件，使 `save_at_boundary` 因存在待处理事件而失败。
        world.publish(0u8);
        assert!(save_boundary_with(&world, &sessions, &mut dirty, &mut store).is_err());
        assert_eq!(dirty, BTreeSet::from([p0]));

        let mut clean_world = build_world(&[p0]);
        place(&mut clean_world, 1, 2, 3, 1);
        save_boundary_with(&clean_world, &sessions, &mut dirty, &mut store).unwrap();
        assert!(dirty.is_empty());
        assert_eq!(store.chunks[&p0].get(LocalPos::new(1, 2, 3)), BlockId(1));
    }

    #[test]
    fn alternating_snapshot_reads_and_boundary_saves_keep_all_edits() {
        let p0 = ChunkPos::new(0, 0, 0);
        let p1 = ChunkPos::new(1, 0, 0);
        let mut world = build_world(&[p0, p1]);
        let sessions = SessionServer::new(SessionConfig::default());
        let mut store = FakeStore::new();
        let mut dirty = BTreeSet::new();

        place(&mut world, 0, 0, 0, 1);
        dirty.insert(p0);
        // 模拟发布读取快照后再执行推进。
        world.step().unwrap();
        assert_eq!(
            world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .unwrap()
                .1
                .chunks[&p0]
                .get(LocalPos::new(0, 0, 0)),
            BlockId(1)
        );

        save_boundary_with(&world, &sessions, &mut dirty, &mut store).unwrap();
        assert!(dirty.is_empty());
        assert_eq!(store.chunks[&p0].get(LocalPos::new(0, 0, 0)), BlockId(1));

        // 下一轮修改不同区块并再次交替推进与落盘。
        place(&mut world, 16, 1, 2, 2);
        dirty.insert(p1);
        world.step().unwrap();
        place(&mut world, 2, 2, 2, 3);
        dirty.insert(p0);
        save_boundary_with(&world, &sessions, &mut dirty, &mut store).unwrap();
        assert!(dirty.is_empty());
        assert_eq!(store.chunks[&p0].get(LocalPos::new(0, 0, 0)), BlockId(1));
        assert_eq!(store.chunks[&p0].get(LocalPos::new(2, 2, 2)), BlockId(1));
        assert_eq!(store.chunks[&p1].get(LocalPos::new(0, 1, 2)), BlockId(1));
    }
}
