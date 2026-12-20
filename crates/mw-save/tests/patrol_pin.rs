//! 开档后台区域巡检与钉住开档时的 `N-1` 代测试。

use mw_save::generation::{DirIo, FaultIo, GenStore, SaveIo};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:sand", 1)).unwrap();
    r
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-patrol-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn wait_patrol(store: &mut DirStore) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        store.poll_patrol();
        if store.pinned_generation().is_none() || !store.problems().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn gen_store_pin_prev_blocks_gc_until_unpinned() {
    let mut store = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = store.begin_commit();
    tx.set_meta(b"m1".to_vec());
    tx.put_region([0, 0, 0], b"r1".to_vec());
    assert_eq!(tx.commit(1).unwrap(), 1);

    let mut tx = store.begin_commit();
    tx.put_region([0, 0, 0], b"r2".to_vec());
    assert_eq!(tx.commit(2).unwrap(), 2);

    assert_eq!(store.pin_prev(), Some(1));
    let mut tx = store.begin_commit();
    tx.put_region([0, 0, 0], b"r3".to_vec());
    assert_eq!(tx.commit(3).unwrap(), 3);

    let io_files = store.into_io();
    assert!(io_files
        .list()
        .unwrap()
        .contains(&"save.1.manifest".to_string()));
    let mut reopened = GenStore::open(io_files).unwrap();
    assert_eq!(reopened.generation(), 3);
    reopened.unpin();
    let _ = reopened.cleanup_orphans().unwrap();
    assert!(!reopened
        .into_io()
        .list()
        .unwrap()
        .contains(&"save.1.manifest".to_string()));
}

#[test]
fn open_writable_patrol_unpins_on_pass_and_keeps_pin_on_corrupt() {
    let d = dir("live");
    let mut s = DirStore::create(
        &d,
        &registry(),
        WorldMeta {
            seed: 5,
            ..Default::default()
        },
    )
    .unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.flush().unwrap(); // gen 2
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(2)));
    s.flush().unwrap(); // gen 3 (prev = gen 2)
    drop(s);

    // 正常巡检通过后自动解除钉住。
    let mut ok = DirStore::open_writable(&d, &registry()).unwrap();
    wait_patrol(&mut ok);
    assert_eq!(ok.pinned_generation(), None);
    assert!(ok.problems().is_empty());
    drop(ok);

    // 注入第 3 代区域文件位翻转（保持字节数不变），巡检应检出损坏并永久钉住第 2 代。
    let m3 = GenStore::open(DirIo::open_readonly(&d).unwrap()).unwrap();
    let reg_name = m3.region_refs()[0].name.clone();
    drop(m3);
    let reg_path = d.join(&reg_name);
    let mut bytes = fs::read(&reg_path).unwrap();
    if let Some(last) = bytes.last_mut() {
        *last ^= 0xff;
    }
    fs::write(&reg_path, &bytes).unwrap();

    let mut bad = DirStore::open_writable(&d, &registry()).unwrap();
    wait_patrol(&mut bad);
    assert_eq!(bad.pinned_generation(), Some(2));
    assert!(!bad.problems().is_empty(), "巡检应报告损坏诊断");

    // 继续提交新代不应回收被钉住的第 2 代。
    bad.write_state("chests", b"after-corrupt").unwrap();
    bad.write_state("chests", b"after-corrupt-2").unwrap();
    assert_eq!(bad.pinned_generation(), Some(2));
    assert!(d.join("save.2.manifest").exists());
    drop(bad);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn gen_store_pin_open_keeps_current_gen_files_across_two_commits() {
    let mut store = GenStore::open(FaultIo::new()).unwrap();
    for (i, r) in [b"r1", b"r2"].into_iter().enumerate() {
        let mut tx = store.begin_commit();
        tx.set_meta(b"m".to_vec());
        tx.put_region([0, 0, 0], r.to_vec());
        assert_eq!(tx.commit(i as u64 + 1).unwrap(), i as u64 + 1);
    }
    let cur_refs = store.region_refs();
    assert_eq!(store.pin_open(), Some(1));
    for r in [b"r3", b"r4"] {
        let mut tx = store.begin_commit();
        tx.put_region([0, 0, 0], r.to_vec());
        tx.commit(9).unwrap();
        store.cleanup_orphans().unwrap();
    }
    let files = store.into_io().list().unwrap();
    assert!(cur_refs.iter().all(|f| files.contains(&f.name)));
}

#[test]
fn patrol_passes_when_two_saves_rewrite_regions_mid_patrol() {
    let d = dir("midsave");
    let mut s = DirStore::create(&d, &registry(), WorldMeta::default()).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.flush().unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(2)));
    s.flush().unwrap();
    drop(s);

    let gate = Arc::new(AtomicBool::new(false));
    let mut s = DirStore::open_writable_gated(&d, &registry(), Arc::clone(&gate)).unwrap();
    // 巡检尚未开始校验：连续存两次档并改写同一批区域。
    for b in [3, 1] {
        s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(b)));
        s.flush().unwrap();
    }
    gate.store(true, Ordering::Release);
    wait_patrol(&mut s);
    assert!(s.problems().is_empty(), "不应误报损坏：{:?}", s.problems());
    assert_eq!(s.pinned_generation(), None, "巡检通过后应解除钉住");
    drop(s);
    let _ = fs::remove_dir_all(&d);
}
