//! 验证联机读盘与权威恢复支持代文件布局。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::save_read::{load_consistent_save, load_consistent_save_with_hook, PublishOptions};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeSet;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

const POS: ChunkPos = ChunkPos::new(0, 0, 0);

fn test_blocks() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    blocks
}

fn write_gen(dir: &std::path::Path, block: BlockId, drop_item: u32, drop_count: u32) -> Result<()> {
    let blocks = test_blocks();
    let mut store = if dir.join("world.txt").try_exists()? {
        DirStore::open(dir, &blocks)?
    } else {
        DirStore::create_generational(
            dir,
            &blocks,
            WorldMeta {
                seed: 7,
                ..Default::default()
            },
        )?
    };
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(0), block);
    store.begin_batch();
    store.put(POS, &chunk);

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    if store.read_state("runtime-meta")?.is_some() {
        world.load(&mut store).unwrap();
    }
    let expected = world.revision(DROPS_ID).unwrap_or(0);
    let payload = format!("spawn 1000 2000 3000 0 0 0 {drop_item} {drop_count} 0");
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: expected + 1,
            expected_revision: expected,
            payload: payload.into_bytes(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(())
}

#[test]
fn load_consistent_generational_save_reads_and_retries_on_concurrent_commit() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("mw-net-gen-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write_gen(&dir, BlockId(1), 1, 2)?;
    let positions = BTreeSet::from([POS]);

    let first = load_consistent_save(&dir, &positions, &PublishOptions::default())?;
    assert_eq!(first.chunks[&POS].get(LocalPos::from_index(0)), BlockId(1));
    assert_eq!(first.drops.drops.len(), 1);
    assert_eq!(first.drops.drops[0].count, 2);

    let bumped = AtomicBool::new(false);
    let retried =
        load_consistent_save_with_hook(&dir, &positions, &PublishOptions::default(), |_| {
            if !bumped.swap(true, Ordering::SeqCst) {
                write_gen(&dir, BlockId(2), 1, 5)?;
            }
            Ok(())
        })?;
    assert!(bumped.load(Ordering::SeqCst));
    assert_eq!(
        retried.chunks[&POS].get(LocalPos::from_index(0)),
        BlockId(2)
    );
    assert_eq!(retried.drops.drops.len(), 2);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn generational_same_gen_coexistence_prefers_runtime_over_mtime_and_newer_gen_wins() -> Result<()> {
    use mw_mod_drops::DropsSystem;
    use std::time::{Duration, SystemTime};

    let dir = std::env::temp_dir().join(format!("mw-net-gen-coexist-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let blocks = test_blocks();
    let mut store = DirStore::create_generational(
        &dir,
        &blocks,
        WorldMeta {
            seed: 7,
            ..Default::default()
        },
    )?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(0), BlockId(1));
    store.begin_batch();
    store.put(POS, &chunk);

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 22 4 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    let mut legacy = DropsSystem::empty();
    legacy.spawn([1., 2., 3.], [0.; 3], 99, 7, 0.);
    store.write_state("drops", &legacy.legacy_bytes())?;
    store.flush()?;

    // 刻意把同代旧域 drops 文件的 mtime 调晚，代文件布局仍应以清单里的 runtime 域为准。
    let drops_file = store.domain_file_name("drops").unwrap();
    let rt_file = store.domain_file_name("runtime-meta").unwrap();
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    fs::OpenOptions::new()
        .write(true)
        .open(dir.join(&rt_file))?
        .set_modified(base)?;
    fs::OpenOptions::new()
        .write(true)
        .open(dir.join(&drops_file))?
        .set_modified(base + Duration::from_secs(60))?;

    let positions = BTreeSet::from([POS]);
    let same_gen = load_consistent_save(&dir, &positions, &PublishOptions::default())?;
    assert_eq!(same_gen.drops.drops.len(), 1);
    assert_eq!(same_gen.drops.drops[0].item, 22);

    // 新一代单独写入 drops（代号严格大于 runtime-meta），应读取较新的 drops 域。
    let mut legacy2 = DropsSystem::empty();
    legacy2.spawn([1., 2., 3.], [0.; 3], 77, 3, 0.);
    store.write_state("drops", &legacy2.legacy_bytes())?;

    let newer_gen = load_consistent_save(&dir, &positions, &PublishOptions::default())?;
    assert_eq!(newer_gen.drops.drops.len(), 1);
    assert_eq!(newer_gen.drops.drops[0].item, 77);
    assert_eq!(newer_gen.drops.drops[0].count, 3);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
