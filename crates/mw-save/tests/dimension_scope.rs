//! `DirStore::in_dimension`：非主维度的区块与状态域与主维度同一代原子提交，同坐标互不相干。

use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::{Path, PathBuf};

const NETHER: &str = "base-nether";

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:glass", 1)).unwrap();
    r
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-dimscope-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn fresh(dir: &Path) -> DirStore {
    DirStore::create_generational(dir, &registry(), WorldMeta::default()).unwrap()
}

fn at() -> ChunkPos {
    ChunkPos::new(0, 0, 0)
}

fn filled(name: &str) -> Chunk {
    Chunk::filled(registry().lookup(name).unwrap())
}

fn first_block(c: Chunk) -> mw_world::BlockId {
    c.iter().next().unwrap().1
}

fn listing(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn same_coordinate_and_domain_are_isolated_and_survive_reopen() {
    let dir = root("iso");
    let reg = registry();
    let mut s = fresh(&dir);
    s.begin_batch();
    s.put(at(), &filled("base:stone"));
    s.write_state("chests", b"main").unwrap();
    s.in_dimension(NETHER, |d| {
        d.put(at(), &filled("base:glass"));
        d.write_state("chests", b"nether").unwrap();
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"nether");
    });
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"main");
    s.flush().unwrap();
    drop(s);

    let mut s = DirStore::open(&dir, &reg).unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    let glass = reg.lookup("base:glass").unwrap();
    assert_eq!(first_block(s.get(at()).unwrap().unwrap()), stone);
    s.in_dimension(NETHER, |d| {
        assert_eq!(first_block(d.get(at()).unwrap().unwrap()), glass);
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"nether");
        assert!(d.get(ChunkPos::new(9, 9, 9)).unwrap().is_none());
    });
    assert_eq!(s.dimension_slugs(), vec![NETHER.to_string()]);
    let names = listing(&dir);
    assert!(
        names.iter().any(|n| n.starts_with("r.base-nether.0.0.0.")),
        "{names:?}"
    );
    assert!(names
        .iter()
        .any(|n| n.starts_with("state.base-nether.chests.")));
    // 额外维度出现后，旧开发版会因版本 3 桩而拒绝打开。
    let stub = fs::read_to_string(dir.join("world.txt")).unwrap();
    assert_eq!(stub, "mw-world-save 3\nlayout manifest\n");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn main_only_saves_never_grow_dimension_files_or_raise_the_stub() {
    let dir = root("main-only");
    let mut s = fresh(&dir);
    s.begin_batch();
    s.put(at(), &filled("base:stone"));
    s.write_state("chests", b"main").unwrap();
    s.flush().unwrap();
    assert!(s.dimension_slugs().is_empty());
    drop(s);
    assert_eq!(
        fs::read_to_string(dir.join("world.txt")).unwrap(),
        "mw-world-save 2\nlayout manifest\n"
    );
    let manifest = fs::read_to_string(dir.join("save.2.manifest")).unwrap();
    assert!(manifest.starts_with("mw-save-manifest 4\n"), "{manifest}");
    assert!(manifest.contains("\nalgo fast64\n"), "{manifest}");
    assert!(!manifest.contains("dim "), "{manifest}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn aborted_batch_leaves_the_previous_generation_readable() {
    let dir = root("abort");
    let reg = registry();
    let mut s = fresh(&dir);
    s.begin_batch();
    s.write_state("chests", b"one").unwrap();
    s.in_dimension(NETHER, |d| d.write_state("chests", b"n-one").unwrap());
    s.flush().unwrap();
    let kept = s.generation().unwrap();

    s.begin_batch();
    s.write_state("chests", b"two").unwrap();
    s.in_dimension(NETHER, |d| {
        d.write_state("chests", b"n-two").unwrap();
        d.put(at(), &filled("base:glass"));
    });
    s.abort_batch();
    assert_eq!(s.generation().unwrap(), kept, "放弃的批次不产生新一代");
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"one");
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"n-one");
    });
    drop(s);
    let mut s = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(s.generation().unwrap(), kept);
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"one");
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"n-one");
    });
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn torn_commit_falls_back_to_a_generation_with_every_dimension_intact() {
    let dir = root("torn");
    let reg = registry();
    let mut s = fresh(&dir);
    s.begin_batch();
    s.write_state("chests", b"one").unwrap();
    s.in_dimension(NETHER, |d| d.write_state("chests", b"n-one").unwrap());
    s.flush().unwrap();
    s.begin_batch();
    s.write_state("chests", b"two").unwrap();
    s.in_dimension(NETHER, |d| d.write_state("chests", b"n-two").unwrap());
    s.flush().unwrap();
    let newest = s.generation().unwrap();
    drop(s);
    // 模拟新一代清单写到一半崩溃：截断最新清单，读档退回上一代，主维度与额外维度同代。
    let name = format!("save.{newest}.manifest");
    let text = fs::read(dir.join(&name)).unwrap();
    fs::write(dir.join(&name), &text[..text.len() / 2]).unwrap();
    let mut s = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"one");
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"n-one");
    });
    assert!(!s.problems().is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn background_mode_commits_dimensions_with_the_same_generation() {
    let dir = root("bg");
    let reg = registry();
    let mut s = fresh(&dir);
    s.enable_background().unwrap();
    s.begin_batch();
    s.write_state("chests", b"main").unwrap();
    s.in_dimension(NETHER, |d| {
        d.put(at(), &filled("base:glass"));
        d.write_state("chests", b"nether").unwrap();
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"nether");
    });
    s.flush().unwrap();
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"nether");
    });
    s.barrier().unwrap();
    let generation = s.generation().unwrap();
    drop(s);
    let mut s = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(s.generation().unwrap(), generation);
    assert_eq!(s.read_state("chests").unwrap().unwrap(), b"main");
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("chests").unwrap().unwrap(), b"nether");
        let glass = reg.lookup("base:glass").unwrap();
        assert_eq!(first_block(d.get(at()).unwrap().unwrap()), glass);
    });
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn declared_empty_dimension_is_kept_and_invalid_names_are_refused() {
    let dir = root("declare");
    let mut s = fresh(&dir);
    s.declare_dimension("industry-deep_space").unwrap();
    assert!(s.declare_dimension("mining").is_err());
    assert!(s.declare_dimension("base-overworld").is_err());
    s.flush().unwrap();
    assert_eq!(s.dimension_slugs(), vec!["industry-deep_space".to_string()]);
    drop(s);
    let s = DirStore::open(&dir, &registry()).unwrap();
    assert_eq!(s.dimension_slugs(), vec!["industry-deep_space".to_string()]);
    let _ = fs::remove_dir_all(dir);
}
