//! 旧布局存档导入成代文件布局：数据不丢、可重跑、损坏文件不被吞。

use mw_save::generation::import_legacy;
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta, GENERATIONAL_STUB};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::PathBuf;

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

fn legacy_world(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-legacy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let meta = WorldMeta {
        seed: 11,
        ..WorldMeta::default()
    };
    let mut s = DirStore::create_legacy(&dir, &registry(), meta).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &chunk(5));
    s.put(ChunkPos::new(-1, 3, 70), &chunk(9));
    s.write_state("chests", b"chest-bytes").unwrap();
    s.write_state("base-furnaces_alt", b"alt").unwrap();
    s.update_meta(|m| {
        m.records.insert("player".into(), "4 5 6".into());
    })
    .unwrap();
    s.flush().unwrap();
    dir
}

#[test]
fn import_keeps_every_chunk_state_and_meta() {
    let dir = legacy_world("keep");
    let rep = import_legacy(&dir).unwrap();
    assert!(!rep.already && rep.generation == 1 && rep.skipped.is_empty());
    assert_eq!((rep.regions, rep.domains), (2, 2));
    assert_eq!(
        std::fs::read_to_string(dir.join("world.txt")).unwrap(),
        GENERATIONAL_STUB
    );
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(!names
        .iter()
        .any(|n| n.ends_with(".mwr") && !n.contains(".1.")));
    assert!(!names.contains(&"state.chests.mws".to_string()));
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    assert!(s.is_generational() && s.meta().seed == 11);
    assert_eq!(s.meta().records["player"], "4 5 6");
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"chest-bytes");
    assert_eq!(s.read_state("base-furnaces_alt").unwrap().unwrap(), b"alt");
    assert!(s
        .get(ChunkPos::new(-1, 3, 70))
        .unwrap()
        .unwrap()
        .iter()
        .eq(chunk(9).iter()));
    assert!(s
        .get(ChunkPos::new(0, 0, 0))
        .unwrap()
        .unwrap()
        .iter()
        .eq(chunk(5).iter()));
}

#[test]
fn rerun_after_interruption_finishes_without_a_new_generation() {
    let dir = legacy_world("rerun");
    let legacy_world_txt = std::fs::read(dir.join("world.txt")).unwrap();
    let legacy_state = std::fs::read(dir.join("state.chests.mws")).unwrap();
    import_legacy(&dir).unwrap();
    // 模拟“清单已提交、桩还没换上、旧文件还在”的中断点。
    std::fs::write(dir.join("world.txt"), legacy_world_txt).unwrap();
    std::fs::write(dir.join("state.chests.mws"), legacy_state).unwrap();
    assert!(!DirStore::open(&dir, &registry()).unwrap().is_generational());
    let rep = import_legacy(&dir).unwrap();
    assert_eq!(rep.generation, 1, "内容相同，不产生新一代");
    assert!(DirStore::open(&dir, &registry()).unwrap().is_generational());
    assert!(!dir.join("state.chests.mws").exists());
}

#[test]
fn already_generational_only_cleans_leftovers() {
    let dir = legacy_world("already");
    import_legacy(&dir).unwrap();
    std::fs::write(dir.join("player.json"), b"{}").unwrap();
    let rep = import_legacy(&dir).unwrap();
    assert!(rep.already && rep.removed == 0);
    assert!(dir.join("player.json").exists(), "不认识的文件不碰");
}

#[test]
fn corrupt_files_are_skipped_and_kept() {
    let dir = legacy_world("corrupt");
    std::fs::write(dir.join("state.chests.mws"), b"garbage-garbage").unwrap();
    let rep = import_legacy(&dir).unwrap();
    assert_eq!(rep.skipped.len(), 1);
    assert!(dir.join("state.chests.mws").exists());
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    assert!(s.read_state("chests").unwrap().is_none());
}

#[test]
fn unreadable_world_txt_is_refused_and_nothing_changes() {
    let dir = legacy_world("badmeta");
    std::fs::write(dir.join("world.txt"), "not a world").unwrap();
    assert!(import_legacy(&dir).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join("world.txt")).unwrap(),
        "not a world"
    );
    assert!(dir.join("state.chests.mws").exists());
}
