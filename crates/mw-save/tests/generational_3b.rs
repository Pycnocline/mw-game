//! 3b 片测试：备份保留侧车与 `.corrupt` 并跳过 `.mw-lock`、只读打开零改写、批次放弃与失败保留。

use mw_save::backup::{create_backup, restore_backup, BACKUPS_DIR};
use mw_save::{read_world_meta, ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::PathBuf;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-gen-3b-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn backup_and_restore_keep_sidecars_and_corrupt_but_skip_lock() {
    let d = dir("backup");
    let meta = WorldMeta {
        seed: 7,
        spawn: Some([1, 2, 3]),
        ..WorldMeta::default()
    };
    let mut s = DirStore::create_generational(&d, &registry(), meta).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"v1").unwrap();
    s.flush().unwrap();

    let sidecars = [
        "player.json",
        "map.bin",
        "waypoints.txt",
        "vitals.txt",
        "diet.txt",
        "cheats.txt",
        "old.corrupt",
    ];
    for name in sidecars {
        fs::write(d.join(name), format!("data:{name}")).unwrap();
    }
    fs::write(d.join(".mw-lock"), "pid=123").unwrap();

    let b = create_backup(&d, 100, 3).unwrap();
    let bdir = d.join(BACKUPS_DIR).join(&b);
    for name in sidecars {
        assert!(bdir.join(name).is_file(), "备份丢失了 {name}");
    }
    assert!(!bdir.join(".mw-lock").exists(), "备份不应包含锁文件");

    fs::write(d.join("player.json"), "changed").unwrap();
    fs::write(d.join(".mw-lock"), "live-lock").unwrap();
    let pre = restore_backup(&d, &b, 200).unwrap();
    assert_eq!(
        fs::read_to_string(d.join("player.json")).unwrap(),
        "data:player.json"
    );
    assert_eq!(fs::read_to_string(d.join(".mw-lock")).unwrap(), "live-lock");
    assert!(d.join(BACKUPS_DIR).join(pre).join("old.corrupt").is_file());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn open_readonly_refuses_writes_and_never_quarantines_corrupt_files() {
    let d = dir("readonly");
    let mut s = DirStore::create_legacy(
        &d,
        &registry(),
        WorldMeta {
            seed: 5,
            ..Default::default()
        },
    )
    .unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.flush().unwrap();
    drop(s);

    fs::write(d.join("state.bad.mws"), b"garbage").unwrap();
    fs::write(d.join("r.1.0.0.mwr"), b"garbage").unwrap();

    let mut ro = DirStore::open_readonly(&d, &registry()).unwrap();
    assert!(ro.read_state("bad").is_err());
    assert!(ro.read_checked(ChunkPos::new(8, 0, 0)).is_err());
    assert_eq!(ro.get(ChunkPos::new(8, 0, 0)).unwrap(), None);
    assert!(!ro.problems().is_empty());
    assert!(ro.write_state("x", b"1").is_err());
    assert!(ro.flush().is_err());
    assert!(ro.update_meta(|m| m.seed = 9).is_err());
    assert!(d.join("state.bad.mws").exists());
    assert!(!d.join("state.bad.corrupt").exists());
    assert!(d.join("r.1.0.0.mwr").exists());
    assert!(!d.join("r.1.0.0.corrupt").exists());

    let _ = fs::remove_dir_all(&d);
}

#[test]
fn abort_batch_discards_buffered_writes_without_advancing_gen() {
    let d = dir("abort");
    let mut s = DirStore::create_generational(
        &d,
        &registry(),
        WorldMeta {
            seed: 9,
            spawn: Some([4, 5, 6]),
            ..Default::default()
        },
    )
    .unwrap();
    let before = s.generation().unwrap();
    assert_eq!(read_world_meta(&d).unwrap().seed, 9);

    s.begin_batch();
    s.write_state("chests", b"draft").unwrap();
    s.update_meta(|m| m.seed = 99).unwrap();
    s.abort_batch();
    s.flush().unwrap();

    assert!(s.generation().unwrap() >= before);
    assert_eq!(s.read_state("chests").unwrap(), None);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn read_world_meta_reads_generational_without_modifying_dir() {
    let d = dir("meta");
    let meta = WorldMeta {
        seed: 42,
        spawn: Some([1, 2, 3]),
        ..Default::default()
    };
    let _ = DirStore::create_generational(&d, &registry(), meta).unwrap();
    fs::write(d.join("save.99.manifest.tmp"), b"half").unwrap();
    let before: Vec<_> = fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let got = read_world_meta(&d).unwrap();
    let after: Vec<_> = fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(got.seed, 42);
    assert_eq!(got.spawn, Some([1, 2, 3]));
    assert_eq!(before, after);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn commit_batch_commits_domains_without_flushing_dirty_chunks() {
    let d = dir("commit-batch");
    let reg = registry();
    let mut s = DirStore::create_generational(
        &d,
        &reg,
        WorldMeta {
            seed: 11,
            spawn: Some([0, 64, 0]),
            ..Default::default()
        },
    )
    .unwrap();
    let gen0 = s.generation().unwrap();
    let pos = ChunkPos::new(0, 0, 0);
    s.put(pos, &Chunk::filled(BlockId(1)));

    s.begin_batch();
    s.write_state("claims", b"home-v1").unwrap();
    s.commit_batch().unwrap();

    assert_eq!(s.generation().unwrap(), gen0 + 1);
    let ro = DirStore::open_readonly(&d, &reg).unwrap();
    assert_eq!(ro.read_checked(pos).unwrap(), None, "脏区块不应被顺带提交");
    drop(ro);
    let mut ro = DirStore::open_readonly(&d, &reg).unwrap();
    assert_eq!(
        ro.read_state("claims").unwrap().as_deref(),
        Some(b"home-v1".as_slice())
    );
    drop(ro);

    // 之后显式 flush 仍能把之前未提交的脏区块落盘。
    s.flush().unwrap();
    let ro = DirStore::open_readonly(&d, &reg).unwrap();
    assert!(ro.read_checked(pos).unwrap().is_some());
    let _ = fs::remove_dir_all(&d);
}
