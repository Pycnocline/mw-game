//! `open_or_upgrade` 自动升级旧布局、备份避让、`InvalidMeta` 不改盘测试。

use mw_migrate::{current_targets, open_or_upgrade, OpenError, Options, Registry};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta, GENERATIONAL_STUB};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry as BlockRegistry};
use std::fs;
use std::path::PathBuf;

fn registry() -> BlockRegistry {
    let mut r = BlockRegistry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-open-layout-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn open_or_upgrade_auto_upgrades_legacy_and_bumps_backup_stamp() {
    let d = dir("upgrade");
    let mut s = DirStore::create_legacy(
        &d,
        &registry(),
        WorldMeta {
            seed: 19,
            spawn: Some([1, 2, 3]),
            ..Default::default()
        },
    )
    .unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"hello").unwrap();
    s.flush().unwrap();
    drop(s);

    fs::create_dir_all(d.join("backups/b.0")).unwrap();
    let opened = open_or_upgrade(
        &d,
        &Registry::default(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open_writable(p, &registry()),
        |_| Ok(()),
    )
    .unwrap();
    let layout = opened.layout.expect("旧布局应执行布局升级");
    assert_eq!(layout.backup.as_deref(), Some("b.1"));
    assert!(opened.store.is_generational());
    assert_eq!(
        fs::read_to_string(d.join("world.txt")).unwrap(),
        GENERATIONAL_STUB
    );
    let mut store = opened.store;
    assert_eq!(
        store.read_state("chests").unwrap().as_deref(),
        Some(&b"hello"[..])
    );
    assert!(store
        .read_checked(ChunkPos::new(0, 0, 0))
        .unwrap()
        .is_some());
    drop(store);
    drop(opened.lock);

    // 再次打开已是代文件布局，不再产生备份或布局升级报告。
    let again = open_or_upgrade(
        &d,
        &Registry::default(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open_writable(p, &registry()),
        |_| Ok(()),
    )
    .unwrap();
    assert!(again.layout.is_none());
    drop(again);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn open_or_upgrade_invalid_meta_leaves_legacy_world_txt_untouched() {
    let d = dir("invalid");
    let _ = DirStore::create_legacy(
        &d,
        &registry(),
        WorldMeta {
            seed: 8,
            ..Default::default()
        },
    )
    .unwrap();
    let before = fs::read_to_string(d.join("world.txt")).unwrap();
    let err = open_or_upgrade(
        &d,
        &Registry::default(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open_writable(p, &registry()),
        |_| Err("bad pin".into()),
    );
    assert!(matches!(err, Err(OpenError::InvalidMeta(_))));
    assert_eq!(fs::read_to_string(d.join("world.txt")).unwrap(), before);
    assert!(!d.join("backups").exists());
    let _ = fs::remove_dir_all(&d);
}
