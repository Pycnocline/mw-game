//! `import_legacy_io` 的逐 I/O 步崩溃注入测试（含撕裂写入）与重跑幂等收敛。

use mw_save::generation::{import_legacy_io, FaultIo, GenStore, SaveIo, Tear};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta, GENERATIONAL_STUB};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::fs;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn legacy_fixture() -> FaultIo {
    let dir = std::env::temp_dir().join(format!("mw-legacy-fault-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut s = DirStore::create_legacy(
        &dir,
        &registry(),
        WorldMeta {
            seed: 31,
            spawn: Some([2, 3, 4]),
            ..Default::default()
        },
    )
    .unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"gold-42").unwrap();
    s.flush().unwrap();
    drop(s);

    let mut io = FaultIo::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let bytes = fs::read(entry.path()).unwrap();
        io.write_file(&name, &bytes).unwrap();
        io.fsync_file(&name).unwrap();
    }
    io.fsync_dir().unwrap();
    let _ = fs::remove_dir_all(&dir);
    io
}

#[test]
fn crash_at_every_step_keeps_either_legacy_or_gen1_and_rerun_converges() {
    let base = legacy_fixture();
    let mut dry = base.clone();
    let full = import_legacy_io(&mut dry).unwrap();
    assert!(!full.already);
    assert_eq!(full.generation, 1);
    let total_ops = dry.ops();
    assert!(total_ops > 0);

    for tear in [Tear::Empty, Tear::Half] {
        for k in 0..total_ops {
            let mut io = base.clone();
            io.crash_at(k);
            let _ = import_legacy_io(&mut io);
            let after = io.restart(tear);
            let world = String::from_utf8(after.read("world.txt").unwrap()).unwrap();
            if world == GENERATIONAL_STUB {
                let store = GenStore::open(after.clone()).unwrap();
                assert_eq!(store.generation(), 1, "tear={tear:?} k={k}");
                assert_eq!(
                    store.read_domain("chests").unwrap().as_deref(),
                    Some(&b"gold-42"[..])
                );
                assert!(store.read_region([0, 0, 0]).unwrap().is_some());
            } else {
                let meta = WorldMeta::from_text(&world).unwrap();
                assert_eq!(meta.seed, 31, "tear={tear:?} k={k}");
                assert!(after.read("r.0.0.0.mwr").is_ok(), "tear={tear:?} k={k}");
                assert!(
                    after.read("state.chests.mws").is_ok(),
                    "tear={tear:?} k={k}"
                );
            }

            let mut rerun = after;
            let done = import_legacy_io(&mut rerun).unwrap();
            assert_eq!(done.generation, 1, "rerun tear={tear:?} k={k}");
            let store = GenStore::open(rerun).unwrap();
            assert_eq!(store.generation(), 1);
            assert_eq!(
                store.read_domain("chests").unwrap().as_deref(),
                Some(&b"gold-42"[..])
            );
            assert!(store.read_region([0, 0, 0]).unwrap().is_some());
        }
    }
}
