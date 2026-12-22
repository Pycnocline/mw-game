//! 随机一致性、双脏集隔离、真实 `DropsModule` 静止掉落物与多线程预算一致性测试。

use super::tests::{build_fixture, make_drop, place};
use super::*;
use crate::authority::boundary::save_boundary_with;
use crate::authority::publish::build_publications;
use crate::authority::terrain::TerrainModule;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, SaveError, StateStore};
use mw_world::{BlockId, Chunk, LocalPos, NameTable};
use std::sync::RwLock;

struct FailingStore {
    chunks: BTreeMap<ChunkPos, Chunk>,
    states: BTreeMap<String, Vec<u8>>,
    fail_flush: bool,
}

impl FailingStore {
    fn new(fail_flush: bool) -> Self {
        Self {
            chunks: BTreeMap::new(),
            states: BTreeMap::new(),
            fail_flush,
        }
    }
}

impl ChunkStore for FailingStore {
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

impl StateStore for FailingStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.states.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.states.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn random_command_sequence_matches_full_rebuild_byte_for_byte() {
    let positions: BTreeSet<ChunkPos> = (0..6).map(|x| ChunkPos::new(x, 0, 0)).collect();
    let (mut st, shared) = build_fixture(&positions, Vec::new());
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut op = 1u64;
    let mut next_id = 1u64;
    let mut expected_rev: BTreeMap<ChunkPos, u64> = positions.iter().map(|&p| (p, 1)).collect();
    for _ in 0..40 {
        let pick = next_u64() % 3;
        let prev_rev = st.next_scene_rev;
        let mut expected_dirty = BTreeSet::new();
        if pick == 0 {
            let cx = (next_u64() % 6) as i32;
            let lx = (next_u64() % 16) as i32;
            let ly = (next_u64() % 16) as i32;
            let lz = (next_u64() % 16) as i32;
            expected_dirty.insert(place(&mut st, cx * 16 + lx, ly, lz, op));
            op += 1;
        } else if pick == 1 {
            let cx = (next_u64() % 6) as i32;
            expected_dirty.insert(ChunkPos::new(cx, 0, 0));
            shared.lock().unwrap().drops.push(make_drop(
                next_id,
                [(cx * 16 + 2) as f32, 1.0, 2.0],
                (next_u64() % 2) as u32,
                (next_u64() % 8 + 1) as u32,
            ));
            next_id += 1;
            st.world.step().unwrap();
        } else {
            let mut g = shared.lock().unwrap();
            if !g.drops.is_empty() {
                let idx = (next_u64() as usize) % g.drops.len();
                let old_cx = (g.drops[idx].pos[0] / 16.0).floor() as i32;
                expected_dirty.insert(ChunkPos::new(old_cx, 0, 0));
                if next_u64() % 2 == 0 {
                    let cx = (next_u64() % 6) as i32;
                    g.drops[idx].pos[0] = (cx * 16 + 3) as f32;
                    expected_dirty.insert(ChunkPos::new(cx, 0, 0));
                } else {
                    g.drops.swap_remove(idx);
                }
            }
            drop(g);
            st.world.step().unwrap();
        }
        let changed = refresh_publications(&mut st).unwrap();
        assert_eq!(changed, expected_dirty.len());
        if changed > 0 {
            for &pos in &expected_dirty {
                expected_rev.insert(pos, prev_rev);
            }
            let terrain = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .unwrap()
                .1;
            let snap = shared.lock().unwrap().clone();
            let guard = st.publications.read().unwrap();
            for &pos in &positions {
                let (check, _) = build_publications(
                    &BTreeSet::from([pos]),
                    (expected_rev[&pos], 0),
                    &terrain.chunks,
                    Some(&snap),
                    &st.blocks,
                    &st.items,
                    true,
                )
                .unwrap();
                assert_eq!(
                    guard[&pos].reply_for_test([0; 32]),
                    check[&pos].reply_for_test([0; 32]),
                    "mismatch at {pos:?}"
                );
            }
        }
    }
}

#[test]
fn alternating_refresh_and_save_boundary_decouple_dirty_sets() {
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    let (mut st, _) = build_fixture(&BTreeSet::from([p0, p1]), Vec::new());

    // 先刷新发布，仅清空 publish_dirty，dirty_chunks 必须保留。
    place(&mut st, 1, 2, 3, 1);
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0]));

    // 再修改 p1，模拟 flush 失败：dirty_chunks 保留，publish_dirty 仍可正常发布。
    place(&mut st, 17, 2, 3, 2);
    let mut store = FailingStore::new(true);
    assert!(save_boundary_with(&st.world, &st.sessions, &mut st.dirty_chunks, &mut store).is_err());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0, p1]));
    assert_eq!(st.publish_dirty, BTreeSet::from([p1]));

    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0, p1]));

    // flush 恢复后落盘成功，清空 dirty_chunks 且两次编辑均已写入存储。
    store.fail_flush = false;
    save_boundary_with(&st.world, &st.sessions, &mut st.dirty_chunks, &mut store).unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(store.chunks[&p0].get(LocalPos::new(1, 2, 3)), BlockId(1));
    assert_eq!(store.chunks[&p1].get(LocalPos::new(1, 2, 3)), BlockId(1));

    // 先落盘再发布：dirty_chunks 清空不影响 publish_dirty。
    place(&mut st, 2, 2, 2, 3);
    save_boundary_with(&st.world, &st.sessions, &mut st.dirty_chunks, &mut store).unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(st.publish_dirty, BTreeSet::from([p0]));
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
}

fn build_real_drops_state(threads: usize) -> AuthorityState {
    let positions: BTreeSet<ChunkPos> = (0..4).map(|x| ChunkPos::new(x, 0, 0)).collect();
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let items = Arc::new(NameTable::from_names(vec!["base:iron".into()]));
    let chunks: BTreeMap<ChunkPos, Chunk> =
        positions.iter().map(|&p| (p, Chunk::default())).collect();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), chunks));
    set.add(DropsModule);
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads,
            ..Default::default()
        })
        .unwrap();
    let terrain = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap().1;
    let drops = world.snapshot_of::<DropsSnapshot>(DROPS_ID).map(|(_, s)| s);
    let (pubs, published_drops) = build_publications(
        &positions,
        (1, 0),
        &terrain.chunks,
        drops,
        &blocks,
        &items,
        true,
    )
    .unwrap();
    AuthorityState::for_test(
        world,
        blocks,
        items,
        Arc::new(RwLock::new(pubs)),
        published_drops,
    )
}

fn spawn_real_drop(st: &mut AuthorityState, x_mm: i32, y_mm: i32, z_mm: i32, op: u64) {
    let expected_revision = st.world.revision(DROPS_ID).unwrap_or(0);
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision,
            payload: format!("spawn {x_mm} {y_mm} {z_mm} 0 0 0 0 1 0").into_bytes(),
        })
        .unwrap();
}

#[test]
fn real_drops_module_stationary_drops_reencode_zero_chunks() {
    let mut st = build_real_drops_state(1);
    spawn_real_drop(&mut st, 2000, 0, 2000, 1);
    spawn_real_drop(&mut st, 18000, 0, 2000, 2);
    // 先结算落地并完成初始发布。
    for _ in 0..5 {
        st.world.step().unwrap();
    }
    let initial = refresh_publications(&mut st).unwrap();
    assert_eq!(initial, 2);
    let rev_after_settle = st.next_scene_rev;
    let encoded_after_settle = st.encoded_chunks;

    for _ in 0..100 {
        st.world.step().unwrap();
        assert_eq!(refresh_publications(&mut st).unwrap(), 0);
    }
    assert_eq!(st.encoded_chunks, encoded_after_settle);
    assert_eq!(st.next_scene_rev, rev_after_settle);
}

#[test]
fn thread_budgets_one_two_four_produce_identical_digest_and_publications() {
    let run = |threads: usize| {
        let mut st = build_real_drops_state(threads);
        place(&mut st, 1, 2, 3, 1);
        place(&mut st, 17, 3, 4, 2);
        spawn_real_drop(&mut st, 2000, 0, 2000, 3);
        spawn_real_drop(&mut st, 34000, 0, 2000, 4);
        refresh_publications(&mut st).unwrap();
        for _ in 0..10 {
            st.world.step().unwrap();
            refresh_publications(&mut st).unwrap();
        }
        place(&mut st, 33, 1, 1, 5);
        refresh_publications(&mut st).unwrap();
        let digest = st.world.digest();
        let replies: BTreeMap<ChunkPos, Vec<u8>> = st
            .publications
            .read()
            .unwrap()
            .iter()
            .map(|(&pos, p)| (pos, p.reply_for_test([0; 32])))
            .collect();
        (digest, replies)
    };
    let r1 = run(1);
    let r2 = run(2);
    let r4 = run(4);
    assert_eq!(r1.0, r2.0);
    assert_eq!(r1.0, r4.0);
    assert_eq!(r1.1, r2.1);
    assert_eq!(r1.1, r4.1);
}
