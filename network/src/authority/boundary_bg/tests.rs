//! 后台存档与推进交错：写盘期间的改动不丢，写不成时原样留着。

use super::super::grants::AuthorityGrants;
use super::super::state::{build_state, handle_request};
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::super::{create_world, AuthorityConfig};
use super::*;
use mw_world::{BlockId, BlockPos, ChunkPos};
use std::path::Path;

fn open(dir: &Path) -> AuthorityState {
    let grants = AuthorityGrants::for_owner(&[7; 32], "me", [home(dir)].into()).unwrap();
    let positions = grants.positions();
    build_state(
        AuthorityConfig::from_saved(dir, grants),
        positions,
        Default::default(),
        mw_session::ReceiptLedger::new(Default::default()),
        Default::default(),
        Default::default(),
    )
    .map(|built| built.0)
    .unwrap()
}

/// 出生点所在的区块。
fn home(dir: &Path) -> ChunkPos {
    let [x, y, z] = mw_save::read_world_meta(dir).unwrap().spawn.unwrap();
    BlockPos::new(x as i32, y as i32, z as i32).chunk()
}

fn place(st: &mut AuthorityState, at: BlockPos, name: &str) {
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op: expected_revision + 1,
            expected_revision,
            payload: format!("place {} {} {} {name}", at.x, at.y, at.z).into_bytes(),
        })
        .unwrap();
    st.mark_chunk_dirty(at.chunk());
}

fn block(st: &AuthorityState, at: BlockPos) -> String {
    let snap = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let BlockId(id) = snap.1.chunks[&at.chunk()].get(at.local());
    st.block_names[id as usize].clone()
}

fn world() -> (tempfile::TempDir, std::path::PathBuf, BlockPos) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    create_world(&dir, 5).unwrap();
    let at = home(&dir).origin();
    (tmp, dir, at)
}

#[test]
fn edits_made_while_writing_stay_dirty_and_reach_the_next_save() {
    let (_tmp, dir, a) = world();
    let b = BlockPos::new(a.x + 1, a.y, a.z);
    let mut st = open(&dir);
    let queue = Arc::new(Queue::new(4));

    place(&mut st, a, "base:stone");
    let first = start(&mut st, dir.clone(), queue.clone()).unwrap().unwrap();
    // 写盘还没收尾：再改同一区块，再发起一次会被婉拒。
    place(&mut st, b, "base:sand");
    assert!(start(&mut st, dir.clone(), queue.clone())
        .unwrap()
        .is_none());
    match queue.next().unwrap() {
        req @ SimRequest::SaveWritten(1) => handle_request(&mut st, req),
        _ => panic!("写完没有通知"),
    }
    first.recv().unwrap().unwrap();
    assert!(
        st.dirty_chunks.contains(&a.chunk()),
        "写盘期间的改动被当成已存"
    );
    let on_disk = open(&dir);
    assert_eq!(block(&on_disk, a), "base:stone");
    assert_ne!(block(&on_disk, b), "base:sand");

    boundary::save_boundary(&mut st, &dir).unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(block(&open(&dir), b), "base:sand");
}

#[test]
fn a_failed_write_keeps_everything_for_the_next_save() {
    let (_tmp, dir, a) = world();
    let mut st = open(&dir);
    place(&mut st, a, "base:stone");
    let (batch, marks) = boundary::stage(&mut st, &dir).unwrap();
    drop(batch);
    assert!(boundary::settle(&mut st, marks, Err(anyhow!("disk full"))).is_err());
    assert!(st.dirty_chunks.contains(&a.chunk()));
    assert!(!st.chests.clone_clean(), "没写成的容器被当成已存");
    boundary::save_boundary(&mut st, &dir).unwrap();
    assert!(st.dirty_chunks.is_empty() && st.chests.clone_clean());
    assert_eq!(block(&open(&dir), a), "base:stone");
}

#[test]
fn a_synchronous_save_waits_for_the_one_being_written() {
    let (_tmp, dir, a) = world();
    let mut st = open(&dir);
    let queue = Arc::new(Queue::new(4));
    place(&mut st, a, "base:stone");
    let first = start(&mut st, dir.clone(), queue.clone()).unwrap().unwrap();
    place(&mut st, a, "base:sand");
    boundary::save_boundary(&mut st, &dir).unwrap();
    first.try_recv().unwrap().unwrap();
    // 迟到的通知不会再动后来的状态。
    handle_request(&mut st, queue.next().unwrap());
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(block(&open(&dir), a), "base:sand");
}

#[test]
fn a_notice_on_its_way_delays_the_save_instead_of_failing_it() {
    let (_tmp, dir, a) = world();
    let mut st = open(&dir);
    let queue = Arc::new(Queue::new(4));
    place(&mut st, a, "base:stone");
    st.world.publish("notice");
    // 后台存档这一拍不发起，也不丢待存的内容；同步存档自己先走一拍。
    assert!(start(&mut st, dir.clone(), queue).unwrap().is_none());
    assert!(st.dirty_chunks.contains(&a.chunk()));
    let before = st.world.now_ms();
    boundary::save_boundary(&mut st, &dir).unwrap();
    assert!(st.world.now_ms() > before);
    assert_eq!(block(&open(&dir), a), "base:stone");
}
