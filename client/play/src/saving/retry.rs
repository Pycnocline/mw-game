//! 保存失败后卸载区块，不得让失败批次里的域出现在稍后的独立刷盘中。
use super::*;
use glam::DVec3;
use mw_save::StateStore;

#[test]
fn failure_then_eviction_waits_for_a_complete_retry() {
    let dir = std::env::temp_dir().join(format!("mw-batch-retry-{}", std::process::id()));
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry).unwrap();
    let mut store = DirStore::create_generational(&dir, &registry, WorldMeta::default()).unwrap();
    store.write_state("chests", b"old").unwrap();
    let old = store.generation().unwrap();
    let mut saving = Saving {
        dir: dir.clone(),
        since: 0.,
        _lock: Some(SaveLock::acquire(&dir).unwrap()),
        scope: None,
        retry_snapshot: false,
        pending: Vec::new(),
        reported_problems: 0,
        source: Arc::new(SavedSource::new(WorldGen::standard(1, palette), store)),
    };
    let first = ChunkPos::new(0, 0, 1);
    let second = ChunkPos::new(-1, 0, 1);
    let save = saving.save(
        vec![(first, Chunk::default())],
        DVec3::ZERO,
        None,
        None,
        |s| {
            s.write_state("chests", b"failed").unwrap();
            s.write_state("partial", b"unfinished").unwrap();
            vec!["模拟其他域保存失败".into()]
        },
    );
    assert!(save.is_err());
    saving.evicted(vec![(second, Chunk::default())]).unwrap();
    let before = DirStore::open(&dir, &registry).unwrap();
    assert_eq!(before.generation(), Some(old));
    assert_eq!(
        before.read_state_checked("chests").unwrap().unwrap(),
        b"old"
    );
    assert!(before.read_checked(second).unwrap().is_none());
    saving
        .save(vec![], DVec3::ZERO, None, None, |s| {
            s.write_state("chests", b"retry").unwrap();
            s.write_state("furnaces", b"retry").unwrap();
            vec![]
        })
        .unwrap();
    let after = DirStore::open(&dir, &registry).unwrap();
    assert_eq!(after.generation(), Some(old + 1));
    for domain in ["chests", "furnaces"] {
        assert_eq!(after.read_state_checked(domain).unwrap().unwrap(), b"retry");
    }
    assert!(after.read_state_checked("partial").unwrap().is_none());
    assert!(after.read_checked(first).unwrap().is_some());
    assert!(after.read_checked(second).unwrap().is_some());
    saving
        .evicted(vec![(ChunkPos::new(2, 0, 0), Chunk::default())])
        .unwrap();
    assert_eq!(
        DirStore::open(&dir, &registry).unwrap().generation(),
        Some(old + 2)
    );
    drop(saving);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn encoding_error_also_defers_evicted_chunks_until_the_retry() {
    use crate::{base_state::FURNACES_ID, Furnace, VoxelGame};
    use mw_stream::StreamConfig;

    let dir = std::env::temp_dir().join(format!("mw-encode-retry-{}", std::process::id()));
    let open = || {
        let cfg = StreamConfig {
            threads: 1,
            ..Default::default()
        };
        VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap()
    };
    let mut game = open();
    let pos = BlockPos::new(-2, 0, 1);
    let furnace = Furnace {
        active_recipe: Some("x".repeat(65536)),
        ..Default::default()
    };
    game.dim
        .simulation
        .edit(FURNACES_ID)
        .unwrap()
        .base
        .furnaces
        .restore(pos, furnace);
    let read = || DirStore::open_readonly(&dir, &Registry::new()).unwrap();
    let old = read().generation().unwrap();
    assert!(game.save().unwrap_err().contains("65536"));
    game.saving
        .as_ref()
        .unwrap()
        .evicted(vec![(pos.chunk(), Chunk::default())])
        .unwrap();
    assert_eq!(read().generation(), Some(old));
    let f = &game.dim.simulation.state().base.furnaces.entries()[&pos];
    f.write().unwrap().active_recipe = None;
    game.save().unwrap();
    let after = read();
    assert_eq!(after.generation(), Some(old + 1));
    assert!(after.read_checked(pos.chunk()).unwrap().is_some());
    assert!(after.read_state_checked("furnaces").unwrap().is_some());
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}
