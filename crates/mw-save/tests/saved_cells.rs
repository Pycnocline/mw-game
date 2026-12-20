//! #937 · 只读批量查询必须和逐区块读取一致，且不会扩大驻留缓存。
use mw_save::{ChunkStore, DirStore, SaveError, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, Registry, AIR};
use std::fs;
use std::path::PathBuf;

fn registry(first: &str, second: &str) -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid(first, 1)).unwrap();
    r.register(BlockDef::solid(second, 2)).unwrap();
    r
}

fn create(tag: &str, legacy: bool) -> (PathBuf, DirStore) {
    let dir = std::env::temp_dir().join(format!(
        "mw-saved-cells-{tag}-{legacy}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    let reg = registry("base:stone", "base:dirt");
    let meta = WorldMeta::default();
    let store = if legacy {
        DirStore::create_legacy(&dir, &reg, meta)
    } else {
        DirStore::create(&dir, &reg, meta)
    };
    (dir, store.unwrap())
}

#[test]
fn order_repeats_missing_chunks_air_and_remapping_survive_both_layouts() {
    let a = BlockPos::new(-1, -1, -1);
    let b = BlockPos::new(-17, -1, -1);
    let c = BlockPos::new(128, 256, 0);
    let missing_chunk = BlockPos::new(-33, -1, -1);
    let missing_region = BlockPos::new(512, 0, 0);
    let air = a.offset([-1, 0, 0]);
    let requests = [c, b, a, missing_chunk, c, air, missing_region, b];
    for legacy in [true, false] {
        let (dir, mut store) = create("read", legacy);
        let mut first = Chunk::default();
        first.set(a.local(), BlockId(1));
        store.put(a.chunk(), &first);
        store.put(b.chunk(), &Chunk::filled(BlockId(2)));
        store.put(c.chunk(), &Chunk::filled(BlockId(1)));
        store.flush().unwrap();
        drop(store);

        let reg = registry("base:dirt", "base:stone");
        let ro = DirStore::open_readonly(&dir, &reg).unwrap();
        let stone = Some(BlockId(2));
        let dirt = Some(BlockId(1));
        assert!(ro.read_saved_cells(&[]).unwrap().is_empty());
        assert_eq!(
            ro.read_saved_cells(&requests).unwrap(),
            [stone, dirt, stone, None, stone, Some(AIR), None, dirt]
        );
        assert_eq!(ro.cached_regions(), 0);
        assert!(ro.problems().is_empty());
        drop(ro);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn mixed_hot_and_cold_regions_preserve_unflushed_changes_and_cache_size() {
    let (dir, mut store) = create("hot", false);
    let a = BlockPos::new(1, 2, 3);
    let b = BlockPos::new(1024, 0, 0);
    for p in [a, b] {
        store.put(p.chunk(), &Chunk::filled(BlockId(1)));
    }
    store.flush().unwrap();
    drop(store);

    let reg = registry("base:stone", "base:dirt");
    let mut store = DirStore::open(&dir, &reg).unwrap();
    store.put(a.chunk(), &Chunk::filled(BlockId(2)));
    assert_eq!(store.cached_regions(), 1);
    assert_eq!(
        store.read_saved_cells(&[b, a]).unwrap(),
        [Some(BlockId(1)), Some(BlockId(2))]
    );
    assert_eq!(store.cached_regions(), 1);
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn corruption_is_reported_only_for_requested_regions_without_modifying_them() {
    let a = BlockPos::new(1, 2, 3);
    let b = BlockPos::new(-128, 0, 0);
    for legacy in [true, false] {
        let (dir, mut store) = create("corrupt", legacy);
        for p in [a, b] {
            store.put(p.chunk(), &Chunk::filled(BlockId(1)));
        }
        store.flush().unwrap();
        let path = dir.join(match store.generation() {
            None => "r.0.0.0.mwr".to_owned(),
            Some(g) => format!("r.0.0.0.{g}.mwr"),
        });
        drop(store);

        let reg = registry("base:stone", "base:dirt");
        let ro = DirStore::open_readonly(&dir, &reg).unwrap();
        let mut data = fs::read(&path).unwrap();
        data[0] ^= 1;
        fs::write(&path, &data).unwrap();
        assert_eq!(ro.read_saved_cells(&[b]).unwrap(), [Some(BlockId(1))]);
        let error = ro.read_saved_cells(&[b, a]).unwrap_err();
        assert!(matches!(error, SaveError::Corrupt(_)));
        assert_eq!(
            error.to_string(),
            ro.read_checked(a.chunk()).unwrap_err().to_string()
        );
        assert_eq!(ro.cached_regions(), 0);
        assert_eq!(fs::read(path).unwrap(), data);
        drop(ro);
        fs::remove_dir_all(dir).unwrap();
    }
}
