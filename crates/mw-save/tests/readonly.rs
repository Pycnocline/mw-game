//! `DirIo::open_readonly` 与 `DirStore::open_readonly` 零修改保证测试。

use mw_save::generation::{DirIo, SaveIo};
use mw_save::{read_world_meta, ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir(tag: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-save-ro-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut map = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        map.insert(name, fs::read(entry.path()).unwrap());
    }
    map
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

#[test]
fn dir_io_open_readonly_rejects_missing_dir_and_all_mutating_ops() {
    let missing = temp_dir("missing");
    assert!(DirIo::open_readonly(&missing).is_err());
    assert!(!missing.exists(), "只读打开不得创建不存在的目录");

    let dir = temp_dir("io");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keep.txt"), b"original").unwrap();
    let before = snapshot(&dir);

    let mut io = DirIo::open_readonly(&dir).unwrap();
    assert_eq!(io.list().unwrap(), vec!["keep.txt"]);
    assert_eq!(io.read("keep.txt").unwrap(), b"original");
    assert_eq!(io.len("keep.txt").unwrap(), Some(8));
    assert!(io.write_file("new.txt", b"x").is_err());
    assert!(io.fsync_file("keep.txt").is_err());
    assert!(io.rename("keep.txt", "moved.txt").is_err());
    assert!(io.replace("keep.txt", "moved.txt").is_err());
    assert!(io.remove("keep.txt").is_err());
    assert!(io.fsync_dir().is_err());
    drop(io);

    assert_eq!(snapshot(&dir), before, "DirIo 只读打开不得修改目录");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_readonly_never_modifies_generational_dir_with_tmp_and_orphans() {
    let dir = temp_dir("gen");
    let reg = registry();
    let mut store = DirStore::create_generational(
        &dir,
        &reg,
        WorldMeta {
            seed: 42,
            spawn: Some([1, 2, 3]),
            ..Default::default()
        },
    )
    .unwrap();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 2, 3), BlockId(1));
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.write_state("alpha", b"hello").unwrap();
    store.flush().unwrap();
    drop(store);

    // 预置崩溃残留的临时文件、受管孤儿文件、损坏残留与非受管侧车文件。
    fs::write(dir.join("save.99.manifest.tmp"), b"half").unwrap();
    fs::write(dir.join("r.9.9.9.1.mwr.tmp"), b"torn").unwrap();
    fs::write(dir.join("r.8.8.8.1.mwr"), b"orphan").unwrap();
    fs::write(dir.join("state.stale.1.mws"), b"stale").unwrap();
    fs::write(dir.join("player.json"), b"{}").unwrap();
    fs::write(dir.join("map.bin"), b"mapdata").unwrap();
    let before = snapshot(&dir);

    assert_eq!(read_world_meta(&dir).unwrap().seed, 42);

    let mut ro = DirStore::open_readonly(&dir, &reg).unwrap();
    assert_eq!(
        ro.read_state("alpha").unwrap().as_deref(),
        Some(b"hello".as_slice())
    );
    assert_eq!(ro.read_state("missing").unwrap(), None);
    assert_eq!(
        ro.read_checked(ChunkPos::new(0, 0, 0))
            .unwrap()
            .unwrap()
            .get(LocalPos::new(1, 2, 3)),
        BlockId(1)
    );
    assert!(ro.write_state("alpha", b"nope").is_err());
    assert!(ro.remove_state("alpha").is_err());
    assert!(ro.update_meta(|m| m.seed = 9).is_err());
    assert!(ro.commit_batch().is_err());
    assert!(ro.flush().is_err());
    drop(ro);

    assert_eq!(snapshot(&dir), before, "只读打开不得增删改任何文件");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_readonly_never_modifies_legacy_dir_with_tmp_orphans_and_corrupt() {
    let dir = temp_dir("legacy");
    let reg = registry();
    let mut store = DirStore::create_legacy(
        &dir,
        &reg,
        WorldMeta {
            seed: 7,
            spawn: Some([0, 64, 0]),
            ..Default::default()
        },
    )
    .unwrap();
    store.write_state("good", b"ok").unwrap();
    store.flush().unwrap();
    drop(store);

    fs::write(dir.join("r.0.0.0.mwr"), b"corrupt-region").unwrap();
    fs::write(dir.join("state.bad.mws"), b"corrupt-state").unwrap();
    fs::write(dir.join("state.bad.tmp123"), b"half").unwrap();
    fs::write(dir.join("waypoints.txt"), b"wp a\t1 2 3\n").unwrap();
    let before = snapshot(&dir);

    assert_eq!(read_world_meta(&dir).unwrap().seed, 7);

    let mut ro = DirStore::open_readonly(&dir, &reg).unwrap();
    assert_eq!(
        ro.read_state("good").unwrap().as_deref(),
        Some(b"ok".as_slice())
    );
    assert!(ro.read_state("bad").is_err());
    assert!(ro.read_checked(ChunkPos::new(0, 0, 0)).is_err());
    assert!(ro.get(ChunkPos::new(0, 0, 0)).is_ok());
    assert!(ro.write_state("good", b"nope").is_err());
    assert!(ro.remove_state("good").is_err());
    assert!(ro.update_meta(|m| m.seed = 9).is_err());
    assert!(ro.commit_batch().is_err());
    assert!(ro.flush().is_err());
    drop(ro);

    assert_eq!(
        snapshot(&dir),
        before,
        "旧布局只读打开不得改名损坏文件或清理临时文件"
    );
    let _ = fs::remove_dir_all(&dir);
}
