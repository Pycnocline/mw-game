//! 世界管理、备份恢复、另存在代文件布局下和旧布局行为一致。

use mw_save::backup::{create_backup, restore_backup};
use mw_save::manage::{copy_world, list_worlds, rename_world, WorldHealth, RECORD_DISPLAY_NAME};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::{Path, PathBuf};

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-gmanage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn world(root: &Path, slug: &str) -> PathBuf {
    let dir = root.join(slug);
    let meta = WorldMeta {
        seed: 21,
        spawn: Some([1, 2, 3]),
        ..WorldMeta::default()
    };
    let mut s = DirStore::create_generational(&dir, &registry(), meta).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"v1").unwrap();
    s.flush().unwrap();
    dir
}

#[test]
fn list_and_rename_read_and_write_the_generation_meta() {
    let root = root("list");
    world(&root, "w1");
    let w = &list_worlds(&root).unwrap()[0];
    assert!(matches!(w.health, WorldHealth::Ok));
    assert_eq!(
        (w.seed, w.spawn, w.display_name.as_str()),
        (Some(21), Some([1, 2, 3]), "w1")
    );
    rename_world(&root, "w1", "w2", Some("新名字")).unwrap();
    let w = &list_worlds(&root).unwrap()[0];
    assert_eq!(
        (w.slug.as_str(), w.display_name.as_str(), w.seed),
        ("w2", "新名字", Some(21))
    );
    let s = DirStore::open(root.join("w2"), &registry()).unwrap();
    assert_eq!(s.meta().records[RECORD_DISPLAY_NAME], "新名字");
}

#[test]
fn copy_world_keeps_a_valid_generational_world() {
    let root = root("copy");
    world(&root, "src");
    copy_world(&root, "src", "dup", Some("副本")).unwrap();
    let mut s = DirStore::open(root.join("dup"), &registry()).unwrap();
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"v1");
    assert_eq!(s.meta().records[RECORD_DISPLAY_NAME], "副本");
}

#[test]
fn backup_holds_only_the_current_generation_and_restores_it() {
    let root = root("backup");
    let dir = world(&root, "w");
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    s.write_state("chests", b"v2").unwrap();
    s.write_state("chests", b"v3").unwrap();
    let gen = s.generation().unwrap();
    drop(s);
    let name = create_backup(&dir, 10, 0).unwrap();
    let in_backup: Vec<String> = fs::read_dir(dir.join("backups").join(&name))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        in_backup
            .iter()
            .filter(|n| n.ends_with(".manifest"))
            .count(),
        1
    );
    assert!(!in_backup
        .iter()
        .any(|n| n.starts_with("state.chests.") && !n.contains(&format!(".{gen}."))));
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    s.write_state("chests", b"later").unwrap();
    drop(s);
    restore_backup(&dir, &name, 11).unwrap();
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"v3");
    assert!(s.problems().is_empty());
}

#[test]
fn fork_terrain_produces_an_independent_generational_world() {
    let root = root("fork");
    let dir = world(&root, "src");
    let src = DirStore::open(&dir, &registry()).unwrap();
    let mut out = src.fork_terrain(root.join("out"), &registry()).unwrap();
    assert!(out.is_generational());
    assert_eq!(out.read_state("chests").unwrap().unwrap(), b"v1");
    out.write_state("chests", b"forked").unwrap();
    let mut back = DirStore::open(root.join("out"), &registry()).unwrap();
    assert_eq!(back.read_state("chests").unwrap().unwrap(), b"forked");
    let mut orig = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(orig.read_state("chests").unwrap().unwrap(), b"v1");
    assert!(back.get(ChunkPos::new(0, 0, 0)).unwrap().is_some());
}

#[test]
fn restoring_a_generation_recovers_player_files_and_keeps_the_pre_restore_copy() {
    let root = root("sidecars");
    let dir = world(&root, "w");
    let files = [
        "player.json",
        "vitals.txt",
        "diet.txt",
        "cheats.txt",
        "waypoints.txt",
    ];
    for name in files {
        fs::write(dir.join(name), format!("old {name}")).unwrap();
    }
    let snapshot = create_backup(&dir, 11, 3).unwrap();
    for name in files {
        fs::write(dir.join(name), format!("new {name}")).unwrap();
    }
    let before = restore_backup(&dir, &snapshot, 12).unwrap();
    for name in files {
        assert_eq!(
            fs::read_to_string(dir.join(name)).unwrap(),
            format!("old {name}")
        );
        let path = dir.join("backups").join(&before).join(name);
        assert_eq!(fs::read_to_string(path).unwrap(), format!("new {name}"));
    }
}
