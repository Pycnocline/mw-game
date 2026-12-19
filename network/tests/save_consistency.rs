//! 验证 `drops` 与 `base-drops` 并存选新、停用 `base:drops` 保护与跨代写入一致读盘。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DropsSystem, DROPS_ID};
use mw_network::save_read::{load_consistent_save, load_consistent_save_with_hook, PublishOptions};
use mw_runtime::{ModuleSet, RawCmd, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const POS: ChunkPos = ChunkPos::new(0, 0, 0);

fn test_blocks() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    blocks
}

fn write_gen(dir: &Path, block: BlockId, drop_item: u32, drop_count: u32) -> Result<()> {
    let blocks = test_blocks();
    if !dir.join("world.txt").try_exists()? {
        let _ = DirStore::create_legacy(dir, &blocks, WorldMeta::default())?;
    }
    let mut store = DirStore::open(dir, &blocks)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(0), block);
    chunk.set(LocalPos::from_index(1), block);
    store.put(POS, &chunk);
    store.flush()?;

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    let _ = world.load(&mut store);
    let expected = world.revision(DROPS_ID).unwrap_or(0);
    let op = expected + 1;
    let payload = format!("spawn 1000 2000 3000 0 0 0 {drop_item} {drop_count} 0");
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision: expected,
            payload: payload.into_bytes(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    Ok(())
}

fn set_mtime(path: &Path, at: SystemTime) -> Result<()> {
    OpenOptions::new()
        .write(true)
        .open(path)?
        .set_modified(at)?;
    Ok(())
}

#[test]
fn coexisting_drops_and_runtime_alt_slot_picks_newer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write_gen(dir.path(), BlockId(1), 11, 2)?;
    // 第二次保存将活跃槽位切至 slot 1（state.base-drops_alt.mws）。
    write_gen(dir.path(), BlockId(2), 22, 5)?;
    let slot0 = dir.path().join("state.base-drops.mws");
    let slot1 = dir.path().join("state.base-drops_alt.mws");
    let rt_meta = dir.path().join("state.runtime-meta.mws");
    assert!(slot1.try_exists()?);
    // 非活跃槽位损坏不得影响有效活跃槽位读取。
    fs::write(&slot0, b"stale-corrupt")?;

    // 同时写入旧版 state.drops.mws，时间戳早于或等于 runtime-meta 时应选用 runtime 活跃槽。
    let mut store = DirStore::open(dir.path(), &test_blocks())?;
    let mut legacy = DropsSystem::empty();
    legacy.spawn([1., 2., 3.], [0.; 3], 99, 7, 0.);
    store.write_state("drops", &legacy.legacy_bytes())?;
    let legacy_path = dir.path().join("state.drops.mws");
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    set_mtime(&rt_meta, base + Duration::from_secs(10))?;
    set_mtime(&legacy_path, base + Duration::from_secs(10))?;

    let positions = BTreeSet::from([POS]);
    let picked_rt = load_consistent_save(dir.path(), &positions, &PublishOptions::default())?;
    assert_eq!(picked_rt.drops.drops.len(), 2);
    assert!(picked_rt.drops.drops.iter().any(|d| d.item == 22));

    // 当旧版 state.drops.mws 修改时间严格晚于 runtime-meta 时，应选用旧槽数据。
    set_mtime(&legacy_path, base + Duration::from_secs(20))?;
    let picked_legacy = load_consistent_save(dir.path(), &positions, &PublishOptions::default())?;
    assert_eq!(picked_legacy.drops.drops.len(), 1);
    assert_eq!(picked_legacy.drops.drops[0].item, 99);
    assert_eq!(picked_legacy.drops.drops[0].count, 7);
    // 源存档中的非活跃坏槽不得被发布端改写或删除。
    assert_eq!(fs::read(&slot0)?, b"stale-corrupt");
    Ok(())
}

#[test]
fn disabled_drops_module_publishes_no_drops_from_either_domain() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write_gen(dir.path(), BlockId(1), 7, 4)?;
    let mut store = DirStore::open(dir.path(), &test_blocks())?;
    let mut legacy = DropsSystem::empty();
    legacy.spawn([0., 1., 0.], [0.; 3], 3, 2, 0.);
    store.write_state("drops", &legacy.legacy_bytes())?;
    let positions = BTreeSet::from([POS]);

    let mut opts = PublishOptions::default();
    opts.disable_module(DROPS_ID);
    let via_opts = load_consistent_save(dir.path(), &positions, &opts)?;
    assert!(via_opts.drops.drops.is_empty());

    // 通过 world.txt 的 modules.disabled 记录停用时同样不得加载掉落物。
    store.update_meta(|m| {
        m.records
            .insert("modules.disabled".into(), format!("base:other,{DROPS_ID}"));
    })?;
    let via_meta = load_consistent_save(dir.path(), &positions, &PublishOptions::default())?;
    assert!(via_meta.drops.drops.is_empty());
    // 停用后源存档文件仍原样保留。
    assert!(dir.path().join("state.base-drops.mws").try_exists()?);
    assert!(dir.path().join("state.drops.mws").try_exists()?);
    Ok(())
}

#[test]
fn cross_generation_write_retries_or_rejects_without_mixing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write_gen(dir.path(), BlockId(1), 10, 1)?;
    let positions = BTreeSet::from([POS]);

    // 首次读取后立即写入第 2 代：读盘层须识别世代变化并重试，返回纯第 2 代快照。
    let save_path = dir.path().to_path_buf();
    let mut attempts = 0usize;
    let retried = load_consistent_save_with_hook(
        dir.path(),
        &positions,
        &PublishOptions::default(),
        |attempt| {
            attempts += 1;
            if attempt == 0 {
                write_gen(&save_path, BlockId(2), 20, 3)?;
            }
            Ok(())
        },
    )?;
    assert_eq!(attempts, 2);
    assert_eq!(
        retried.chunks[&POS].get(LocalPos::from_index(0)),
        BlockId(2)
    );
    assert_eq!(retried.drops.drops.len(), 2);

    // 持续跨代写入超过重试上限时必须报错拒绝混读。
    let opts = PublishOptions {
        max_retries: 2,
        ..Default::default()
    };
    let mut count = 100u32;
    let err = load_consistent_save_with_hook(dir.path(), &positions, &opts, |_| {
        count += 1;
        write_gen(&save_path, BlockId(1), count, 1)
    })
    .err()
    .expect("expected concurrent write error");
    assert!(err.to_string().contains("concurrently"), "{err}");

    // 多线程并发写盘与读取：每次成功返回均须保持区块与掉落物世代一致。
    let writer_dir = dir.path().to_path_buf();
    let stop = Arc::new(Mutex::new(false));
    let stop_w = stop.clone();
    let writer = std::thread::spawn(move || -> Result<()> {
        for gen in 0u32..10 {
            if *stop_w.lock().unwrap() {
                break;
            }
            let block = if gen % 2 == 0 { BlockId(1) } else { BlockId(2) };
            let mut store = DirStore::open(&writer_dir, &test_blocks())?;
            let mut chunk = Chunk::default();
            chunk.set(LocalPos::from_index(0), block);
            chunk.set(LocalPos::from_index(1), block);
            store.put(POS, &chunk);
            store.flush()?;
        }
        Ok(())
    });
    for _ in 0..8 {
        if let Ok(snap) = load_consistent_save(dir.path(), &positions, &PublishOptions::default()) {
            let b0 = snap.chunks[&POS].get(LocalPos::from_index(0));
            let b1 = snap.chunks[&POS].get(LocalPos::from_index(1));
            assert_eq!(b0, b1, "must never observe mixed chunk edit");
        }
    }
    *stop.lock().unwrap() = true;
    writer.join().unwrap()?;
    Ok(())
}
