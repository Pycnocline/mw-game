//! 新建与已有世界重进（热/冷缓存）基准场景。

use super::cache::{copy_dir_recursive, drop_dir_cache, warm_dir_cache, TempDir};
use super::probe::{all_targets_ready, place_nearby_block, playable_ready, verify_controls, DT};
use super::stats::peak_rss_kib;
use crate::game::VoxelGame;
use mw_player::FrameInput;
use mw_stream::{QueuePeaks, StreamConfig};
use mw_world::{BlockId, BlockPos};
use std::path::Path;
use std::time::{Duration, Instant};

/// 单次进入场景（新建或重进）的测量结果。
#[derive(Clone, Debug)]
pub struct EnterSample {
    pub playable_collision_us: u64,
    pub playable_us: u64,
    pub view_ready_us: u64,
    pub target_chunks: usize,
    pub loaded_chunks: usize,
    pub meshed_chunks: usize,
    pub queue_peaks: QueuePeaks,
    pub peak_rss_kib: Option<u64>,
    pub cache_method: String,
    pub edit_persisted: Option<bool>,
}

/// 准备一个包含已确认修改并已完整落盘的主存档目录，返回 `(temp_dir, edited_pos, edited_block)`。
pub fn prepare_saved_world(
    seed: i64,
    cfg: &StreamConfig,
    timeout: Duration,
) -> Result<(TempDir, BlockPos, BlockId), String> {
    let dir = TempDir::create("mw-bench-master")?;
    let mut game = VoxelGame::open(Some(dir.path().to_path_buf()), seed, cfg.clone())?;
    let started = Instant::now();
    let mut targets = Vec::new();
    while started.elapsed() < timeout {
        game.frame(&FrameInput::default(), DT);
        if targets.is_empty() && playable_ready(&game) {
            targets = game.target_chunks();
        }
        if !targets.is_empty() && all_targets_ready(&game, &targets).0 && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    if targets.is_empty() || !playable_ready(&game) {
        return Err("准备存档超时：出生点附近未能就绪".to_string());
    }
    let placed_pos = place_nearby_block(&mut game)?;
    let placed_id = game
        .block(placed_pos)
        .ok_or_else(|| "准备存档失败：放置方块不可读".to_string())?;
    game.save()?;
    drop(game);
    Ok((dir, placed_pos, placed_id))
}

/// 执行单次新建世界或已有世界重进（热/冷缓存），同时采集可操作耗时与视距就绪耗时。
pub fn run_enter_once(
    master_save: Option<(&Path, BlockPos, BlockId)>,
    cold_cache: bool,
    seed: i64,
    cfg: &StreamConfig,
    timeout: Duration,
) -> Result<EnterSample, String> {
    let run_dir = TempDir::create("mw-bench-run")?;
    let cache_method = match master_save {
        None => "empty_dir".to_string(),
        Some((src, _, _)) => {
            copy_dir_recursive(src, run_dir.path())?;
            if cold_cache {
                drop_dir_cache(run_dir.path())?
            } else {
                let (files, bytes) = warm_dir_cache(run_dir.path())?;
                format!("warm_page_cache ({files} {bytes} files/bytes)")
            }
        }
    };

    let t0 = Instant::now();
    let mut game = VoxelGame::open(Some(run_dir.path().to_path_buf()), seed, cfg.clone())?;
    let mut playable_collision_us: Option<u64> = None;
    let mut playable_us: Option<u64> = None;
    let mut targets = Vec::new();
    let mut edit_persisted = None;

    let sample = loop {
        if t0.elapsed() >= timeout {
            let (loaded, meshed) = if targets.is_empty() {
                (game.stats().loaded, 0)
            } else {
                let (_, l, m) = all_targets_ready(&game, &targets);
                (l, m)
            };
            return Err(format!(
                "超时({}ms)：playable_col={:?} playable={:?} loaded={loaded} meshed={meshed}/{}",
                timeout.as_millis(),
                playable_collision_us,
                playable_us,
                targets.len()
            ));
        }
        game.frame(&FrameInput::default(), DT);
        if playable_collision_us.is_none() && playable_ready(&game) {
            playable_collision_us = Some(t0.elapsed().as_micros() as u64);
            targets = game.target_chunks();
            if let Some((_, pos, expected)) = master_save {
                edit_persisted = Some(game.block(pos) == Some(expected));
            }
            verify_controls(&mut game)?;
            playable_us = Some(t0.elapsed().as_micros() as u64);
        }
        if playable_us.is_some() {
            let (ok, loaded, meshed) = all_targets_ready(&game, &targets);
            if ok && game.stream_is_idle() {
                let timings = game.stream_timings();
                break EnterSample {
                    playable_collision_us: playable_collision_us.unwrap_or(0),
                    playable_us: playable_us.unwrap_or(0),
                    view_ready_us: t0.elapsed().as_micros() as u64,
                    target_chunks: targets.len(),
                    loaded_chunks: loaded,
                    meshed_chunks: meshed,
                    queue_peaks: timings.queue_peaks,
                    peak_rss_kib: peak_rss_kib(),
                    cache_method,
                    edit_persisted,
                };
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    drop(game);
    Ok(sample)
}
