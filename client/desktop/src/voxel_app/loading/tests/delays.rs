//! 加载页 5 秒延迟桩测试：验证扫描、世界装配与首批网格等待均不阻塞窗口线程且动画持续推进。

use super::super::state::{LoadStep, LoadingCoordinator};
use super::super::worker::continue_flow::{run_continue_with, ContinueHooks};
use super::super::worker::WorkerMsg;
use super::memory_prepared;
use mw_ui::loading_screen::{LoadingKind, LoadingPhase};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn assert_non_blocking_five_second_wait(
    rx: mpsc::Receiver<WorkerMsg>,
    kind: LoadingKind,
    phase: LoadingPhase,
) {
    let mut coord = LoadingCoordinator::new();
    let id = coord.begin(kind, phase).unwrap();
    assert!(coord.mark_first_frame_drawn());
    let start = Instant::now();
    let (mut last_tick, mut next_sec) = (start, 1u64);
    let mut samples = vec![coord.ui.indeterminate_segment().0];
    let (mut resized, mut focused, mut closed, mut finished) = (None, None, None, false);
    while start.elapsed() < Duration::from_secs(20) {
        let now = Instant::now();
        coord.ui.advance(
            now.saturating_duration_since(last_tick)
                .as_secs_f32()
                .min(0.1),
        );
        last_tick = now;
        loop {
            match rx.try_recv() {
                Ok(WorkerMsg::Phase { job_id, phase }) if job_id == id => {
                    coord.on_phase(id, phase);
                }
                Ok(WorkerMsg::Prepared { job_id, .. } | WorkerMsg::Failed { job_id, .. })
                    if job_id == id =>
                {
                    finished = true;
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        let elapsed = start.elapsed();
        if resized.is_none() && elapsed >= Duration::from_millis(200) {
            resized = Some(elapsed);
        }
        if focused.is_none() && elapsed >= Duration::from_millis(400) {
            focused = Some(elapsed);
        }
        if closed.is_none() && elapsed >= Duration::from_millis(600) {
            closed = Some(elapsed);
        }
        if next_sec <= 4 && elapsed >= Duration::from_secs(next_sec) {
            samples.push(coord.ui.indeterminate_segment().0);
            next_sec += 1;
        }
        if finished && next_sec > 4 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(resized.unwrap() < Duration::from_secs(2));
    assert!(focused.unwrap() < Duration::from_secs(2));
    assert!(closed.unwrap() < Duration::from_secs(2));
    assert_eq!(samples.len(), 5, "{samples:?}");
    assert!(
        samples.windows(2).all(|w| (w[1] - w[0]).abs() > 0.01),
        "{samples:?}"
    );
    assert!(finished);
}

#[test]
fn five_second_scan_delay_keeps_window_thread_responsive_and_animating() {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let handle = std::thread::spawn({
        let cancel = cancel.clone();
        move || {
            let hooks = ContinueHooks {
                scan: &|| {
                    std::thread::sleep(Duration::from_secs(5));
                    (Vec::new(), Vec::new())
                },
                open_one: &|_, _, _| unreachable!(),
            };
            run_continue_with(1, &cancel, &tx, &hooks);
        }
    });
    assert_non_blocking_five_second_wait(rx, LoadingKind::Load, LoadingPhase::ScanSaves);
    handle.join().unwrap();
}

#[test]
fn five_second_world_prep_delay_keeps_window_thread_responsive_and_animating() {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let handle = std::thread::spawn({
        let cancel = cancel.clone();
        move || {
            let hooks = ContinueHooks {
                scan: &|| (vec![PathBuf::from("demo-save")], Vec::new()),
                open_one: &|_, _, _| {
                    std::thread::sleep(Duration::from_secs(5));
                    Ok(Some(memory_prepared()))
                },
            };
            run_continue_with(1, &cancel, &tx, &hooks);
        }
    });
    assert_non_blocking_five_second_wait(rx, LoadingKind::Load, LoadingPhase::LoadWorld);
    handle.join().unwrap();
}

#[test]
fn five_second_mesh_wait_delay_animates_determinate_bar_without_reaching_full() {
    let mut coord = LoadingCoordinator::new();
    let id = coord
        .begin(LoadingKind::Create, LoadingPhase::PrepareChunks)
        .unwrap();
    coord.mark_first_frame_drawn();
    coord.on_prepared(id);
    coord.on_chunk_progress(5, 9);
    assert_eq!(coord.step, LoadStep::PrepareChunks);
    let start = Instant::now();
    let (mut last, mut next_sec, mut sheen) = (start, 1u64, vec![coord.ui.sheen_offset()]);
    let mut handled = false;
    while start.elapsed() < Duration::from_millis(5050) {
        let now = Instant::now();
        coord
            .ui
            .advance(now.saturating_duration_since(last).as_secs_f32().min(0.1));
        last = now;
        handled |= start.elapsed() >= Duration::from_millis(300);
        let frac = coord.ui.displayed_fraction().unwrap();
        assert!((5.0 / 9.0 - 1e-4..1.0).contains(&frac));
        if next_sec <= 4 && start.elapsed() >= Duration::from_secs(next_sec) {
            sheen.push(coord.ui.sheen_offset());
            next_sec += 1;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(handled && sheen.len() == 5);
    assert!(
        sheen.windows(2).all(|w| (w[1] - w[0]).abs() > 0.01),
        "{sheen:?}"
    );
}
