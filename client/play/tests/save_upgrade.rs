//! `VoxelGame` 存档锁、生成器版本钉选与未知版本拒绝打开测试。

use mw_play::VoxelGame;
use mw_save::DirStore;
use mw_stream::StreamConfig;
use mw_world::Registry;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-pin-{name}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn new_world_writes_v1_generator_pin_and_locks_directory() {
    let d = temp_dir("pin-lock");
    let game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    assert!(d.join(".mw-lock").exists());

    let text = mw_save::read_world_meta(&d).unwrap();
    assert_eq!(
        text.records.get("generator.version").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        text.records.get("generator.preset").map(String::as_str),
        Some("standard")
    );

    let concurrent = VoxelGame::open(Some(d.clone()), 2026, cfg());
    assert!(concurrent.is_err(), "同一存档目录不允许并发打开");

    drop(game);
    assert!(!d.join(".mw-lock").exists());

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    drop(reopened);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn legacy_missing_pin_opens_and_unknown_pin_is_refused() {
    let d = temp_dir("legacy");
    let game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    drop(game);

    // 移除 generator.* 记录模拟历史存档，应默认按 v1/standard 打开。
    let mut store = DirStore::open(&d, &Registry::new()).unwrap();
    store
        .update_meta(|m| {
            m.records.remove("generator.version");
            m.records.remove("generator.preset");
        })
        .unwrap();
    drop(store);
    let legacy = VoxelGame::open(Some(d.clone()), 123, cfg()).unwrap();
    drop(legacy);

    // 写入未知生成器版本，应拒绝打开且不改写 world.txt。
    let mut store = DirStore::open(&d, &Registry::new()).unwrap();
    store
        .update_meta(|m| {
            m.records.insert("generator.version".into(), "99".into());
        })
        .unwrap();
    drop(store);
    let before_gen = DirStore::open_readonly(&d, &Registry::new())
        .unwrap()
        .generation()
        .unwrap();
    let before = fs::read_to_string(d.join(format!("save.{before_gen}.manifest"))).unwrap();
    let err = VoxelGame::open(Some(d.clone()), 123, cfg())
        .err()
        .expect("未知生成器版本必须拒绝打开");
    assert!(err.contains("99"), "unexpected error: {err}");
    assert_eq!(
        fs::read_to_string(d.join(format!("save.{before_gen}.manifest"))).unwrap(),
        before
    );
    assert!(!d.join(".mw-lock").exists());

    let _ = fs::remove_dir_all(d);
}
