//! 另存、备份恢复不能丢额外维度（含空维度声明）。

use mw_save::backup::{create_backup, restore_backup};
use mw_save::generation::{DirIo, GenStore};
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
    let d = std::env::temp_dir().join(format!("mw-gfork-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// 主维度一个区块、一个状态域，再另写一代：两个额外维度（一个有内容，一个为空声明）。
fn world_with_dims(root: &Path) -> PathBuf {
    let dir = root.join("src");
    let meta = WorldMeta {
        seed: 7,
        ..WorldMeta::default()
    };
    let mut s = DirStore::create_generational(&dir, &registry(), meta).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"main").unwrap();
    s.flush().unwrap();
    drop(s);
    let mut g = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = g.begin_commit();
    tx.put_region_in("base-nether", [0, 0, 0], vec![5; 20]);
    tx.put_domain_in("base-nether", "chests", b"nether".to_vec());
    tx.declare_dim("base-end");
    tx.commit(0).unwrap();
    dir
}

fn dims_of(dir: &Path) -> (Vec<String>, usize, usize) {
    let g = GenStore::open(DirIo::new(dir).unwrap()).unwrap();
    let m = g.manifest().unwrap();
    (
        m.dims.iter().cloned().collect(),
        m.dim_regions.len(),
        m.dim_domains.len(),
    )
}

#[test]
fn fork_terrain_keeps_extra_dimensions() {
    let root = root("fork");
    let dir = world_with_dims(&root);
    let want = dims_of(&dir);
    assert_eq!(want, (vec!["base-end".into(), "base-nether".into()], 1, 1));
    let src = DirStore::open(&dir, &registry()).unwrap();
    drop(src.fork_terrain(root.join("out"), &registry()).unwrap());
    assert_eq!(dims_of(&root.join("out")), want);
    let g = GenStore::open(DirIo::new(root.join("out")).unwrap()).unwrap();
    assert_eq!(
        g.read_region_in("base-nether", [0, 0, 0]).unwrap().unwrap(),
        vec![5; 20]
    );
    assert_eq!(
        g.read_domain_in("base-nether", "chests").unwrap().unwrap(),
        b"nether"
    );
    assert_eq!(g.read_domain("chests").unwrap().unwrap(), b"main");
}

#[test]
fn backup_and_restore_keep_extra_dimensions() {
    let root = root("backup");
    let dir = world_with_dims(&root);
    let want = dims_of(&dir);
    let name = create_backup(&dir, 10, 0).unwrap();
    // 备份之后再提交一代没有额外维度内容的改动，然后恢复。
    let mut s = DirStore::open(&dir, &registry()).unwrap();
    s.write_state("chests", b"later").unwrap();
    drop(s);
    restore_backup(&dir, &name, 11).unwrap();
    assert_eq!(dims_of(&dir), want);
    let g = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    assert_eq!(g.read_domain("chests").unwrap().unwrap(), b"main");
}
