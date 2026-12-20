//! `DirStore` 后台写盘模式：读写一致、落盘保证、开档巡检期间不丢文件。

use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-dsbg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:dirt", 2)).unwrap();
    r
}

fn chunk(i: usize) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    c.set(LocalPos::from_index(i), BlockId(2));
    c
}

fn same(a: &Chunk, b: &Chunk) -> bool {
    a.iter().eq(b.iter())
}

fn create(name: &str) -> (DirStore, PathBuf, Registry) {
    let dir = temp(name);
    let reg = registry();
    let meta = WorldMeta {
        seed: 7,
        ..WorldMeta::default()
    };
    let mut s = DirStore::create(&dir, &reg, meta).unwrap();
    s.enable_background().unwrap();
    (s, dir, reg)
}

#[test]
fn writes_are_readable_before_and_after_commit_and_survive_reopen() {
    let (mut s, dir, reg) = create("rw");
    let p = ChunkPos::new(1, 0, 2);
    s.put(p, &chunk(3));
    s.begin_batch();
    s.write_state("chests", b"abc").unwrap();
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"abc");
    assert!(same(&s.get(p).unwrap().unwrap(), &chunk(3)));
    s.flush().unwrap();
    // 暂存、在途、已提交，三个阶段都读得到。
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"abc");
    assert!(same(&s.get(p).unwrap().unwrap(), &chunk(3)));
    s.barrier().unwrap();
    assert!(same(&s.get(p).unwrap().unwrap(), &chunk(3)));
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"abc");
    assert_eq!(s.generation(), Some(2));
    drop(s);
    let mut r = DirStore::open(&dir, &reg).unwrap();
    assert!(same(&r.get(p).unwrap().unwrap(), &chunk(3)));
    assert_eq!(r.read_state("chests").unwrap().unwrap(), b"abc");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn drop_waits_for_unsent_content() {
    let (mut s, dir, reg) = create("drop");
    for i in 0..5 {
        s.put(ChunkPos::new(i, 0, 0), &chunk(i as usize));
    }
    s.write_state("loose", b"x").unwrap();
    drop(s);
    let mut r = DirStore::open(&dir, &reg).unwrap();
    for i in 0..5 {
        assert!(r.get(ChunkPos::new(i, 0, 0)).unwrap().is_some());
    }
    assert_eq!(r.read_state("loose").unwrap().unwrap(), b"x");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn removed_domain_reads_as_absent_immediately() {
    let (mut s, dir, _) = create("rm");
    s.write_state("a", b"1").unwrap();
    s.barrier().unwrap();
    s.remove_state("a").unwrap();
    assert!(s.read_state("a").unwrap().is_none());
    s.barrier().unwrap();
    assert!(s.read_state("a").unwrap().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn background_mode_after_patrolled_open_loses_nothing_over_many_commits() {
    let dir = temp("patrol");
    let reg = registry();
    {
        let mut s = DirStore::create(&dir, &reg, WorldMeta::default()).unwrap();
        for i in 0..4 {
            s.put(ChunkPos::new(i * 9, 0, 0), &chunk(i as usize));
        }
        s.flush().unwrap();
    }
    let mut s = DirStore::open_writable(&dir, &reg).unwrap();
    s.enable_background().unwrap();
    for round in 0..6 {
        s.put(ChunkPos::new(100 + round, 0, 0), &chunk(round as usize));
        s.write_state("round", &[round as u8]).unwrap();
        s.barrier().unwrap();
        s.poll_patrol();
    }
    drop(s);
    let mut r = DirStore::open(&dir, &reg).unwrap();
    for i in 0..4 {
        assert!(same(
            &r.get(ChunkPos::new(i * 9, 0, 0)).unwrap().unwrap(),
            &chunk(i as usize)
        ));
    }
    for round in 0..6 {
        assert!(r.get(ChunkPos::new(100 + round, 0, 0)).unwrap().is_some());
    }
    assert_eq!(r.read_state("round").unwrap().unwrap(), vec![5u8]);
    assert!(r.problems().is_empty(), "{:?}", r.problems());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn dir_store_stays_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<DirStore>();
}
