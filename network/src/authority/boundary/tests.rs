//! 安全边界的先后与失败处理。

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
