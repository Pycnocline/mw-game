//! 坏档恢复、陈旧锁回收与半成品新建世界目录清理测试。

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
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

fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

fn valid_mwst_garbage(version: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = b"MWST".to_vec();
    body.extend_from_slice(&version.to_le_bytes());
    body.extend_from_slice(payload);
    body.extend_from_slice(&fnv1a(&body).to_le_bytes());
    body
}

#[test]
fn corrupt_runtime_and_pack_state_checksum_are_quarantined_and_world_opens() {
    let d = temp_dir("bad-checksum");
    let mut game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    game.save().unwrap();
    drop(game);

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

    // 再次写入损坏的同类文件，应使用唯一备份与隔离名继续恢复。
    fs::write(d.join("state.runtime_local.mws"), b"MWST\x02corrupt-again").unwrap();
    let reopened2 = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("repeated corruption should still reopen cleanly");
    let corrupt_copies = fs::read_dir(&d)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("state.runtime_local.mws.") && n.ends_with(".corrupt"))
        .count();
    assert_eq!(
        corrupt_copies, 2,
        "repeated quarantine should keep both corrupt copies"
    );
    drop(reopened2);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn valid_mwst_with_garbage_payload_degrades_cleanly_without_aborting_open() {
    let d = temp_dir("garbage-payload");
    let mut game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    game.save().unwrap();
    drop(game);

    // 合法 MWST 帧 + 合法 FNV-1a 校验和，但载荷为垃圾字节。
    fs::write(
        d.join("state.runtime_local.mws"),
        valid_mwst_garbage(99, b"garbage-runtime-payload"),
    )
    .unwrap();
    fs::write(
        d.join("state.machines.mws"),
        valid_mwst_garbage(1, b"garbage-machines-payload"),
    )
    .unwrap();
    fs::write(
        d.join("state.pipes_items.mws"),
        valid_mwst_garbage(1, b"garbage-pipes-payload"),
    )
    .unwrap();
    fs::write(
        d.join("state.workshop_thermal.mws"),
        valid_mwst_garbage(1, b"garbage-thermal-payload"),
    )
    .unwrap();

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg())
        .expect("garbage payloads inside valid MWST framing should degrade gracefully");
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
