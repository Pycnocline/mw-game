//! 布局升级：备份在先，导入后能按新布局打开，重跑安全。

use mw_migrate::{needs_layout_upgrade, upgrade_layout};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::path::PathBuf;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn legacy(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-layout-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = DirStore::create_legacy(
        &dir,
        &registry(),
        WorldMeta {
            seed: 3,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    s.put(ChunkPos::new(1, 1, 1), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"abc").unwrap();
    s.flush().unwrap();
    dir
}

#[test]
fn upgrade_backs_up_first_then_opens_in_the_new_layout() {
    let dir = legacy("basic");
    assert!(needs_layout_upgrade(&dir).unwrap());
    let rep = upgrade_layout(&dir, 100, 3).unwrap();
    let backup = rep.backup.clone().unwrap();
    assert!(dir.join("backups").join(&backup).join("world.txt").exists());
    // 备份里是旧布局，可以直接恢复。
    let old = std::fs::read_to_string(dir.join("backups").join(&backup).join("world.txt")).unwrap();
    assert!(old.starts_with("mw-world-save 1"));
    assert!(!needs_layout_upgrade(&dir).unwrap());
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    assert!(s.is_generational());
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"abc");
    assert!(s.get(ChunkPos::new(1, 1, 1)).unwrap().is_some());
}

#[test]
fn rerun_on_upgraded_world_makes_no_second_backup() {
    let dir = legacy("rerun");
    upgrade_layout(&dir, 100, 3).unwrap();
    let again = upgrade_layout(&dir, 101, 3).unwrap();
    assert!(again.backup.is_none() && again.import.already);
    assert!(!dir.join("backups").join("b.101").exists());
}

#[test]
fn missing_world_txt_is_an_error() {
    let dir = std::env::temp_dir().join(format!("mw-layout-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(needs_layout_upgrade(&dir).is_err());
}
