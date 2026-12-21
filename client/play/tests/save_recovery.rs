//! 坏档恢复、陈旧锁回收与半成品新建世界目录清理测试。

use mw_play::{SaveNotice, VoxelGame};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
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
    let d = std::env::temp_dir().join(format!(
        "mw-play-recovery-{name}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn corrupt_runtime_and_pack_state_checksum_are_quarantined_and_world_opens() {
    let d = temp_dir("bad-checksum");
    let mut meta = WorldMeta {
        seed: 2026,
        spawn: Some([0, 64, 0]),
        ..Default::default()
    };
    meta.records.insert("overrides".into(), String::new());
    let mut store = DirStore::create_legacy(&d, &Registry::new(), meta).unwrap();
    store.flush().unwrap();
    drop(store);

    let files = [
        "state.runtime_local.mws",
        "state.machines.mws",
        "state.pipes_items.mws",
        "state.workshop_thermal.mws",
    ];
    for name in files {
        fs::write(d.join(name), b"MWST\x01corrupt-bytes").unwrap();
    }

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("bad checksum state files should be quarantined and world should still open");
    for name in files {
        assert!(
            !d.join(name).exists(),
            "{name} should have been quarantined"
        );
        assert!(
            d.join(format!("{name}.corrupt")).exists(),
            "{name}.corrupt should exist"
        );
    }
    drop(reopened);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn corrupt_newest_generation_falls_back_to_previous_and_world_opens() {
    let d = temp_dir("bad-gen");
    let mut game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    game.save().unwrap();
    game.save().unwrap();
    drop(game);

    let latest = DirStore::open_readonly(&d, &Registry::new())
        .unwrap()
        .generation()
        .unwrap();
    assert!(latest >= 2);
    fs::write(
        d.join(format!("save.{latest}.manifest")),
        b"mw-save-manifest 2\nbroken\n",
    )
    .unwrap();

    let mut reopened = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("corrupt newest manifest should fall back to previous generation");
    let notices = reopened.take_save_notices();
    assert!(
        notices.iter().any(|n| matches!(
            n,
            SaveNotice::ReadProblem(reason) if reason.contains(&format!("第 {latest} 代"))
        )),
        "回退到上一代必须提示：{notices:?}"
    );
    drop(reopened);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn valid_mwst_with_garbage_payload_degrades_cleanly_without_aborting_open() {
    let d = temp_dir("garbage-payload");
    let mut game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    game.save().unwrap();
    drop(game);

    let mut store = DirStore::open(&d, &Registry::new()).unwrap();
    store.begin_batch();
    store
        .write_state("runtime_local", b"garbage-runtime-payload")
        .unwrap();
    store
        .write_state("machines", b"garbage-machines-payload")
        .unwrap();
    store
        .write_state("pipes_items", b"garbage-pipes-payload")
        .unwrap();
    store
        .write_state("workshop_thermal", b"garbage-thermal-payload")
        .unwrap();
    store.flush().unwrap();
    drop(store);

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("garbage payloads inside valid generational state should degrade gracefully");
    drop(reopened);
    let _ = fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn stale_lock_is_recovered_when_opening_world() {
    let d = temp_dir("stale-lock");
    let game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    drop(game);

    let mut child = std::process::Command::new("sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let dead_pid = child.id();
    let _ = child.wait();
    fs::write(d.join(".mw-lock"), format!("pid={dead_pid}\n")).unwrap();

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("world with stale lock from dead pid should reopen");
    assert!(d.join(".mw-lock").exists());
    drop(reopened);
    assert!(!d.join(".mw-lock").exists());
    let _ = fs::remove_dir_all(d);
}

#[test]
fn partial_new_world_dir_without_world_txt_does_not_block_fresh_open() {
    let d = temp_dir("partial-dir");
    fs::create_dir_all(&d).unwrap();
    // 只有空锁文件或杂项文件，没有 world.txt。
    let _ = fs::write(d.join("temp.partial"), b"half");
    let game = VoxelGame::open(Some(d.clone()), 2026, cfg())
        .expect("partial directory without world.txt should initialize cleanly");
    assert!(d.join("world.txt").exists());
    drop(game);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn failed_create_under_file_path_leaves_no_partial_dir() {
    let root = temp_dir("bad-parent");
    fs::create_dir_all(&root).unwrap();
    let blocker = root.join("not-a-dir");
    fs::write(&blocker, b"file").unwrap();
    let target = blocker.join("child-world");

    let err = VoxelGame::open(Some(target.clone()), 2026, cfg());
    assert!(err.is_err());
    assert!(!target.exists());
    let _ = fs::remove_dir_all(root);
}
