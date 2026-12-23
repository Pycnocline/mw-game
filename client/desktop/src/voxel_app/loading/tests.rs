//! 加载状态机、坏档回退、取消清理与过期结果丢弃测试。

mod delays;

use super::state::{remove_incomplete_dir, LoadStep, LoadingCoordinator, NewDirGuard};
use super::worker::continue_flow::{
    build_continue_failure, build_continue_notes, run_continue_with, ContinueHooks,
};
use super::worker::{finish_single, PreparedWorld, WorkerMsg};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_ui::loading_screen::{LoadingKind, LoadingPhase};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("mw-loading-{tag}-{}-{nanos}", std::process::id()))
}

pub(super) fn memory_prepared() -> PreparedWorld {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let game = VoxelGame::new(7, cfg).unwrap();
    PreparedWorld {
        world: None,
        settings: mw_ui::Settings::default(),
        radius_h: 2,
        game,
        hosted: None,
        notes: Vec::new(),
        created_guard: None,
    }
}

#[test]
fn state_machine_debounces_discards_stale_and_supports_retry() {
    let mut coord = LoadingCoordinator::new();
    let first = coord
        .begin(LoadingKind::Create, LoadingPhase::PrepareDir)
        .unwrap();
    assert_eq!(
        coord.begin(LoadingKind::Load, LoadingPhase::ScanSaves),
        None
    );
    assert!(coord.mark_first_frame_drawn() && !coord.mark_first_frame_drawn());

    let (new_dir, existing) = (temp_dir("new-world"), temp_dir("existing-world"));
    std::fs::create_dir_all(&new_dir).unwrap();
    std::fs::create_dir_all(&existing).unwrap();
    std::fs::write(existing.join("world.txt"), "keep").unwrap();
    coord.record_created_dir(first, new_dir.clone());
    assert!(!coord.on_phase(first + 99, LoadingPhase::LoadWorld));
    assert!(!coord.on_prepared(first + 99));
    let to_clean = coord.fail(first);
    assert_eq!(to_clean.as_deref(), Some(new_dir.as_path()));
    remove_incomplete_dir(to_clean.as_deref());
    assert!(!new_dir.exists() && existing.join("world.txt").exists());

    let second = coord
        .begin(LoadingKind::Load, LoadingPhase::ValidateSave)
        .unwrap();
    assert_ne!(first, second);
    assert!(coord.mark_first_frame_drawn());
    assert!(!coord.on_phase(first, LoadingPhase::LoadWorld));
    assert!(!coord.on_prepared(first));
    assert!(coord.on_prepared(second) && coord.step == LoadStep::PrepareAudio);
    assert!(coord.finish_ready(second) && coord.step == LoadStep::Ready);
    let _ = std::fs::remove_dir_all(&existing);
}

#[test]
fn continue_skips_bad_save_and_all_fail_preserves_existing_saves() {
    let root = temp_dir("continue");
    let (bad, good) = (root.join("bad-newest"), root.join("good-older"));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::create_dir_all(&good).unwrap();
    std::fs::write(bad.join("world.txt"), "corrupt-keep").unwrap();
    std::fs::write(good.join("world.txt"), "valid-keep").unwrap();

    let (tx, rx) = mpsc::channel();
    let cancel = AtomicBool::new(false);
    let calls = AtomicUsize::new(0);
    let hooks = ContinueHooks {
        scan: &|| {
            (
                vec![bad.clone(), good.clone()],
                vec![("meta-bad".into(), "bad".into())],
            )
        },
        open_one: &|dir, _, _| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                assert_eq!(dir, bad);
                Err("damaged".into())
            } else {
                assert_eq!(dir, good);
                Ok(Some(memory_prepared()))
            }
        },
    };
    run_continue_with(1, &cancel, &tx, &hooks);
    let (mut saw_retry, mut prepared) = (false, None);
    for msg in rx.try_iter() {
        match msg {
            WorkerMsg::Detail { text: Some(_), .. } => saw_retry = true,
            WorkerMsg::Prepared { prepared: p, .. } => prepared = Some(p),
            _ => {}
        }
    }
    assert!(saw_retry && prepared.unwrap().notes.len() >= 2);
    assert!(build_continue_notes(None, &["x".into()])[0].contains("x"));

    let (tx2, rx2) = mpsc::channel();
    let fail_hooks = ContinueHooks {
        scan: &|| (vec![bad.clone()], Vec::new()),
        open_one: &|_, _, _| Err("broken".into()),
    };
    run_continue_with(2, &cancel, &tx2, &fail_hooks);
    let failed = rx2
        .try_iter()
        .find_map(|m| match m {
            WorkerMsg::Failed { error, .. } => Some(error),
            _ => None,
        })
        .unwrap();
    assert!(failed.contains("broken") && build_continue_failure(None, &[]).contains("没有可继续"));
    assert_eq!(
        std::fs::read_to_string(bad.join("world.txt")).unwrap(),
        "corrupt-keep"
    );
    assert_eq!(
        std::fs::read_to_string(good.join("world.txt")).unwrap(),
        "valid-keep"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_dir_guard_removes_only_incomplete_new_directory() {
    let root = temp_dir("guard");
    let (new_dir, old_dir) = (root.join("created"), root.join("existing"));
    std::fs::create_dir_all(&new_dir).unwrap();
    std::fs::create_dir_all(&old_dir).unwrap();
    std::fs::write(new_dir.join("partial"), "x").unwrap();
    std::fs::write(old_dir.join("world.txt"), "intact").unwrap();
    let slot = Arc::new(Mutex::new(None));
    {
        let mut guard = NewDirGuard::new(slot.clone());
        guard.arm(new_dir.clone());
    }
    assert!(!new_dir.exists() && slot.lock().unwrap().is_none());
    assert_eq!(
        std::fs::read_to_string(old_dir.join("world.txt")).unwrap(),
        "intact"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cancel_race_cleans_up_new_dir_when_prepared_is_buffered_or_send_fails() {
    let root = temp_dir("cancel-race");
    let old_dir = root.join("existing");
    std::fs::create_dir_all(&old_dir).unwrap();
    std::fs::write(old_dir.join("world.txt"), "safe").unwrap();

    // 交错 1：Prepared 已写入通道缓冲区，窗口线程未轮询就取消并释放 rx。
    let buffered_dir = root.join("new-buffered");
    std::fs::create_dir_all(&buffered_dir).unwrap();
    std::fs::write(buffered_dir.join("partial"), "p").unwrap();
    let slot1 = Arc::new(Mutex::new(None));
    let mut g1 = NewDirGuard::new(slot1.clone());
    g1.arm(buffered_dir.clone());
    let (tx1, rx1) = mpsc::channel();
    let cancel1 = AtomicBool::new(false);
    finish_single(1, &cancel1, &tx1, Some(g1), Ok(Some(memory_prepared())));
    assert!(buffered_dir.exists(), "must stay alive while queued in rx");
    drop(rx1);
    assert!(!buffered_dir.exists(), "dropping rx must clean up new dir");
    assert!(slot1.lock().unwrap().is_none());

    // 交错 2：取消已释放 rx，后台线程随后在 finish_single 中执行 tx.send 返回 Err。
    let rejected_dir = root.join("new-rejected");
    std::fs::create_dir_all(&rejected_dir).unwrap();
    std::fs::write(rejected_dir.join("partial"), "p").unwrap();
    let slot2 = Arc::new(Mutex::new(None));
    let mut g2 = NewDirGuard::new(slot2.clone());
    g2.arm(rejected_dir.clone());
    let (tx2, rx2) = mpsc::channel();
    drop(rx2);
    let cancel2 = AtomicBool::new(false);
    finish_single(2, &cancel2, &tx2, Some(g2), Ok(Some(memory_prepared())));
    assert!(
        !rejected_dir.exists(),
        "rejected send must clean up new dir"
    );
    assert!(slot2.lock().unwrap().is_none());

    // 交错 3：正常进入 Play 解除守卫后，新世界目录必须完整保留。
    let ready_dir = root.join("new-ready");
    std::fs::create_dir_all(&ready_dir).unwrap();
    std::fs::write(ready_dir.join("world.txt"), "done").unwrap();
    let slot3 = Arc::new(Mutex::new(None));
    let mut g3 = NewDirGuard::new(slot3.clone());
    g3.arm(ready_dir.clone());
    let (tx3, rx3) = mpsc::channel();
    finish_single(3, &cancel2, &tx3, Some(g3), Ok(Some(memory_prepared())));
    if let Ok(WorkerMsg::Prepared { mut prepared, .. }) = rx3.try_recv() {
        let _ = prepared.created_guard.as_mut().unwrap().disarm();
        drop(prepared);
    } else {
        panic!("expected Prepared message");
    }
    assert!(ready_dir.join("world.txt").exists());
    assert_eq!(
        std::fs::read_to_string(old_dir.join("world.txt")).unwrap(),
        "safe"
    );
    let _ = std::fs::remove_dir_all(&root);
}
