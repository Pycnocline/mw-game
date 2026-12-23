//! 服务端停留留存测试：阈值、多人去重、无副作用（不触碰 `publish_dirty` / `chunk_revs`）、淘汰保护与落盘清理。

use crate::authority::boundary::save_boundary_with;
use crate::authority::service::AuthorityConfig;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TERRAIN_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, SaveError, StateStore};
use mw_session::{Config as SessionConfig, Server as SessionServer};
use mw_world::{Chunk, ChunkPos, NameTable, DEFAULT_DWELL_MS};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

struct MemStore {
    chunks: BTreeMap<ChunkPos, Chunk>,
    states: BTreeMap<String, Vec<u8>>,
}

impl MemStore {
    fn new() -> Self {
        Self {
            chunks: BTreeMap::new(),
            states: BTreeMap::new(),
        }
    }
}

impl ChunkStore for MemStore {
    fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        Ok(self.chunks.get(&pos).cloned())
    }
    fn put(&mut self, pos: ChunkPos, chunk: &Chunk) {
        self.chunks.insert(pos, chunk.clone());
    }
    fn flush(&mut self) -> Result<(), SaveError> {
        Ok(())
    }
}

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.states.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.states.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

fn test_state(positions: &[ChunkPos]) -> AuthorityState {
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), BTreeMap::new()));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for &p in positions {
        st.install_with_limit(p, Chunk::default(), 64, &[]).unwrap();
    }
    // 清空挂载本身产生的发布脏标记，单独观察停留留存的副作用。
    st.publish_dirty.clear();
    st
}

#[test]
fn server_dwell_retains_without_side_effects_and_protects_from_eviction() {
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    let far = ChunkPos::new(10, 0, 0);
    let mut st = test_state(&[p0, p1, far]);
    let rev_before = st.world.revision(TERRAIN_ID);

    // 119 秒：多名重叠玩家也只按时间算一次，不留存。
    st.step_dwell_with(&[p0, p1], 119_000);
    assert!(st.dirty_chunks.is_empty());
    assert!(st.publish_dirty.is_empty());
    assert!(st.chunk_revs.is_empty());

    // 再推进 1 秒：仅已驻留且被覆盖的 p0、p1 进入 dirty_chunks，far 不进入。
    st.step_dwell_with(&[p0, p1], 1_000);
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0, p1]));
    // 绝不触发 publish_dirty / chunk_revs / 地形修订号变化。
    assert!(st.publish_dirty.is_empty());
    assert!(st.chunk_revs.is_empty());
    assert_eq!(st.world.revision(TERRAIN_ID), rev_before);

    // 写盘前受驻留淘汰保护：上限为 3 时挂入新块，淘汰的是干净块 far，而不是留存块 p0/p1。
    let incoming = ChunkPos::new(5, 0, 0);
    st.install_with_limit(incoming, Chunk::default(), 3, &[])
        .unwrap();
    assert!(st.is_resident(p0));
    assert!(st.is_resident(p1));
    assert!(!st.is_resident(far));
    assert!(st.is_resident(incoming));

    // 安全边界落盘后，p0/p1 写入存储且 dirty_chunks 清空。
    let sessions = SessionServer::new(SessionConfig::default());
    let mut store = MemStore::new();
    save_boundary_with(&st.world, &sessions, &mut st.dirty_chunks, &mut store).unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert!(store.chunks.contains_key(&p0));
    assert!(store.chunks.contains_key(&p1));
    assert!(!store.chunks.contains_key(&incoming));
}

#[test]
fn server_config_exposes_default_and_custom_dwell_threshold() {
    let mut cfg = AuthorityConfig::new("tmp", Default::default());
    assert_eq!(cfg.dwell_retain_ms, DEFAULT_DWELL_MS);
    cfg.dwell_retain_ms = 0;

    let mut st = test_state(&[ChunkPos::new(0, 0, 0)]);
    st.dwell.set_threshold_ms(cfg.dwell_retain_ms);
    st.step_dwell_with(&[ChunkPos::new(0, 0, 0)], 500_000);
    assert!(st.dirty_chunks.is_empty());

    st.dwell.set_threshold_ms(5_000);
    st.step_dwell_with(&[ChunkPos::new(0, 0, 0)], 5_000);
    assert!(st.dirty_chunks.contains(&ChunkPos::new(0, 0, 0)));
}
