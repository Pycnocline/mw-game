//! `DirStore` 的代文件布局：新建、批次提交、重开、旧程序拒绝读桩。

use mw_save::{ChunkStore, DirStore, SaveError, StateStore, WorldMeta, GENERATIONAL_STUB};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-gstore-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:dirt", 2)).unwrap();
    r
}

fn chunk(seed: u32) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    c.set(LocalPos::from_index(seed as usize), BlockId(2));
    c
}

fn create(name: &str) -> (DirStore, PathBuf) {
    let dir = temp(name);
    let meta = WorldMeta {
        seed: 7,
        ..WorldMeta::default()
    };
    let s = DirStore::create_generational(&dir, &registry(), meta).unwrap();
    (s, dir)
}

#[test]
fn world_txt_is_a_stub_old_programs_refuse() {
    let (_s, dir) = create("stub");
    let text = std::fs::read_to_string(dir.join("world.txt")).unwrap();
    assert_eq!(text, GENERATIONAL_STUB);
    assert!(matches!(
        WorldMeta::from_text(&text),
        Err(SaveError::Version(2))
    ));
}

#[test]
fn chunks_state_and_meta_survive_reopen() {
    let (mut s, dir) = create("reopen");
    assert_eq!(s.generation(), Some(1));
    for (i, p) in [ChunkPos::new(0, 0, 0), ChunkPos::new(-1, 2, 40)]
        .into_iter()
        .enumerate()
    {
        s.put(p, &chunk(i as u32 + 3));
    }
    s.write_state("chests", b"abc").unwrap();
    s.update_meta(|m| {
        m.records.insert("player".into(), "1 2 3".into());
    })
    .unwrap();
    s.flush().unwrap();
    let mut back = DirStore::open(&dir, &registry()).unwrap();
    assert!(back.is_generational() && back.problems().is_empty());
    assert_eq!(back.meta().records["player"], "1 2 3");
    assert_eq!(back.read_state("chests").unwrap().unwrap(), b"abc");
    assert!(back.read_state("nope").unwrap().is_none());
    let got = back.get(ChunkPos::new(-1, 2, 40)).unwrap().unwrap();
    assert!(got.iter().eq(chunk(4).iter()));
    assert!(back.read_checked(ChunkPos::new(0, 0, 0)).unwrap().is_some());
    assert!(back.get(ChunkPos::new(9, 9, 9)).unwrap().is_none());
}

#[test]
fn a_batch_commits_exactly_one_generation() {
    let (mut s, dir) = create("batch");
    let before = s.generation().unwrap();
    s.begin_batch();
    s.put(ChunkPos::new(0, 0, 0), &chunk(1));
    s.write_state("a", b"1").unwrap();
    s.write_state("b", b"2").unwrap();
    s.update_meta(|m| {
        m.records.insert("k".into(), "v".into());
    })
    .unwrap();
    assert_eq!(
        s.read_state("a").unwrap().unwrap(),
        b"1",
        "批次内能读到刚写的域"
    );
    assert_eq!(s.generation().unwrap(), before, "flush 之前不产生新一代");
    s.flush().unwrap();
    assert_eq!(s.generation().unwrap(), before + 1);
    // 什么都没变的再次 flush 不产生新一代，也不重写文件。
    s.begin_batch();
    s.write_state("a", b"1").unwrap();
    s.flush().unwrap();
    assert_eq!(s.generation().unwrap(), before + 1);
    let back = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(back.generation(), Some(before + 1));
}

#[test]
fn unbatched_state_writes_commit_immediately() {
    let (mut s, dir) = create("single");
    s.write_state("a", b"1").unwrap();
    assert_eq!(s.generation(), Some(2));
    let mut back = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(back.read_state("a").unwrap().unwrap(), b"1");
}

#[test]
fn legacy_layout_is_unchanged_and_not_generational() {
    let dir = temp("legacy");
    let mut s = DirStore::create_legacy(&dir, &registry(), WorldMeta::default()).unwrap();
    s.write_state("a", b"1").unwrap();
    assert!(!s.is_generational() && s.generation().is_none());
    assert!(dir.join("state.a.mws").exists());
    s.begin_batch();
    s.write_state("a", b"2").unwrap();
    assert!(std::fs::read(dir.join("state.a.mws")).is_ok());
}

#[test]
fn creating_over_an_existing_world_is_refused() {
    let (_s, dir) = create("twice");
    assert!(DirStore::create_generational(&dir, &registry(), WorldMeta::default()).is_err());
}

#[test]
fn discarding_an_incomplete_batch_keeps_dirty_chunks_for_the_full_retry() {
    let (mut s, dir) = create("discard");
    let pos = ChunkPos::new(0, 1, -1);
    s.write_state("a", b"before").unwrap();
    let n = s.generation().unwrap();
    s.begin_batch();
    s.put(pos, &chunk(9));
    s.remove_state("a").unwrap();
    s.write_state("failed", b"partial").unwrap();
    s.abort_batch();
    assert!(s.read_state_checked("failed").unwrap().is_none());
    assert_eq!(s.generation(), Some(n));
    s.begin_batch();
    s.write_state("b", b"after").unwrap();
    s.flush().unwrap();
    let mut back = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(back.generation(), Some(n + 1));
    assert_eq!(back.read_state_checked("a").unwrap().unwrap(), b"before");
    assert_eq!(back.read_state_checked("b").unwrap().unwrap(), b"after");
    assert!(back.read_state_checked("failed").unwrap().is_none());
    assert!(back.get(pos).unwrap().unwrap().iter().eq(chunk(9).iter()));
}
