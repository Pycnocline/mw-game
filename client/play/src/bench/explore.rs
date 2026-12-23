//! 连续探索基准场景（固定路线疾跑、折返、对角线与返回出生点）。

use super::cache::TempDir;
use super::probe::{
    all_targets_ready, count_rollbacks, is_clipping, place_nearby_block, playable_ready,
    yaw_delta_px, DT,
};
use super::stats::{peak_rss_kib, summarize_us, Percentiles};
use crate::game::VoxelGame;
use glam::Vec2;
use mw_player::{FrameInput, MoveInput};
use mw_stream::{QueuePeaks, StreamConfig};
use mw_world::{BlockId, BlockPos};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// 连续探索场景的测量结果。
#[derive(Clone, Debug)]
pub struct ExploreSample {
    pub threads: usize,
    pub steps: usize,
    pub sim_secs: f64,
    pub wall_ms: f64,
    pub paced_realtime: bool,
    pub step_us: Percentiles,
    pub wait_loaded_us: Percentiles,
    pub wait_meshed_us: Percentiles,
    pub queue_peaks: QueuePeaks,
    pub peak_rss_kib: Option<u64>,
    pub distance_traveled: f32,
    pub chunks_loaded_end: usize,
    pub chunks_visited: usize,
    pub confirmed_edits: usize,
    pub clip_through_events: usize,
    pub clip_through_frames: usize,
    pub rollback_count: usize,
    pub duplicate_delivery_count: Option<usize>,
    pub duplicate_delivery_note: String,
    pub first_clip_detail: Option<String>,
    pub first_rollback_detail: Option<String>,
}

/// 执行固定路线连续探索场景，验证帧耗时、队列峰值、等待耗时与零缺陷不变量。
pub fn run_explore(
    seed: i64,
    cfg: &StreamConfig,
    explore_secs: u64,
    paced_realtime: bool,
    settle_timeout: Duration,
) -> Result<ExploreSample, String> {
    let dir = TempDir::create("mw-bench-explore")?;
    let mut game = VoxelGame::open(Some(dir.path().to_path_buf()), seed, cfg.clone())?;
    let settle_start = Instant::now();
    let mut targets = Vec::new();
    while settle_start.elapsed() < settle_timeout {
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
        return Err("探索预热超时：出生点附近未能就绪".to_string());
    }

    let spawn = game.spawn();
    let total_steps = (explore_secs.max(1) * 60) as usize;
    let step_budget = Duration::from_secs_f64(1.0 / 60.0);
    let mut step_samples_us = Vec::with_capacity(total_steps);
    let mut visited_chunks = HashSet::new();
    let mut confirmed_edits: HashMap<BlockPos, BlockId> = HashMap::new();
    let mut prev_pos = game.player().body.pos;
    let mut distance_traveled = 0.0f32;
    let mut clip_through_events = 0usize;
    let mut clip_through_frames = 0usize;
    let mut was_clipping = false;
    let mut first_clip_detail = None;
    let mut rollback_count = 0usize;
    let mut first_rollback_detail = None;

    let explore_start = Instant::now();
    let mut next_tick = explore_start + step_budget;
    for step in 0..total_steps {
        let frac = step as f32 / total_steps as f32;
        let target_yaw = route_yaw(frac, step, game.player().body.pos, spawn);
        let jump = step % 48 == 0;
        let input = FrameInput {
            mouse_delta: Vec2::new(yaw_delta_px(&game, target_yaw), 0.0),
            movement: MoveInput {
                forward: 1.0,
                sprint: true,
                jump,
                ..MoveInput::default()
            },
            sprint_pressed: step == 0,
            ..FrameInput::default()
        };
        let t_step = Instant::now();
        game.frame(&input, DT);
        step_samples_us.push(t_step.elapsed().as_micros() as u64);

        let cur = game.player().body.pos;
        let dx = cur.x - prev_pos.x;
        let dz = cur.z - prev_pos.z;
        distance_traveled += (dx * dx + dz * dz).sqrt() as f32;
        prev_pos = cur;
        visited_chunks.insert(
            BlockPos::new(
                cur.x.floor() as i32,
                cur.y.floor() as i32,
                cur.z.floor() as i32,
            )
            .chunk(),
        );

        let clipping = is_clipping(&game);
        if clipping {
            clip_through_frames += 1;
            if !was_clipping {
                clip_through_events += 1;
                if first_clip_detail.is_none() {
                    first_clip_detail = Some(format!(
                        "step={step} pos=({:.2},{:.2},{:.2})",
                        cur.x, cur.y, cur.z
                    ));
                }
            }
        }
        was_clipping = clipping;

        if step > 0 && step % 600 == 0 {
            let prev_pitch = game.player().look.pitch;
            if let Ok(pos) = place_nearby_block(&mut game) {
                if let Some(id) = game.block(pos) {
                    confirmed_edits.insert(pos, id);
                }
            }
            let sens = game.player().cfg.sensitivity;
            if sens.abs() > 1e-9 {
                let dp = (game.player().look.pitch - prev_pitch) / sens;
                game.frame(
                    &FrameInput {
                        mouse_delta: Vec2::new(0.0, dp),
                        ..FrameInput::default()
                    },
                    DT,
                );
            }
        }
        if step % 30 == 0 && !confirmed_edits.is_empty() {
            let rb = count_rollbacks(&game, &confirmed_edits);
            if rb > 0 && first_rollback_detail.is_none() {
                first_rollback_detail = Some(format!("step={step} rollbacks={rb}"));
            }
            rollback_count = rollback_count.max(rb);
        }

        if paced_realtime {
            let now = Instant::now();
            if next_tick > now {
                std::thread::sleep(next_tick - now);
            }
            next_tick += step_budget;
            if next_tick < Instant::now() {
                next_tick = Instant::now() + step_budget;
            }
        }
    }

    let wall_ms = explore_start.elapsed().as_secs_f64() * 1000.0;
    let timings = game.stream_timings();
    let (loaded_wait, meshed_wait) = game.stream_wait_samples();
    let (duplicate_delivery_count, duplicate_delivery_note) = duplicate_delivery_status();
    rollback_count = rollback_count.max(count_rollbacks(&game, &confirmed_edits));

    Ok(ExploreSample {
        threads: cfg.threads,
        steps: total_steps,
        sim_secs: total_steps as f64 * f64::from(DT),
        wall_ms,
        paced_realtime,
        step_us: summarize_us(&step_samples_us),
        wait_loaded_us: summarize_us(loaded_wait),
        wait_meshed_us: summarize_us(meshed_wait),
        queue_peaks: timings.queue_peaks,
        peak_rss_kib: peak_rss_kib(),
        distance_traveled,
        chunks_loaded_end: game.stats().loaded,
        chunks_visited: visited_chunks.len(),
        confirmed_edits: confirmed_edits.len(),
        clip_through_events,
        clip_through_frames,
        rollback_count,
        duplicate_delivery_count,
        duplicate_delivery_note,
        first_clip_detail,
        first_rollback_detail,
    })
}

fn route_yaw(frac: f32, step: usize, cur: glam::DVec3, spawn: glam::DVec3) -> f32 {
    if frac < 0.35 {
        std::f32::consts::FRAC_PI_2
    } else if frac < 0.50 {
        3.0 * std::f32::consts::FRAC_PI_2
    } else if frac < 0.80 {
        if (step / 300) % 2 == 0 {
            std::f32::consts::FRAC_PI_4
        } else {
            3.0 * std::f32::consts::FRAC_PI_4
        }
    } else {
        (spawn.x - cur.x).atan2(-(spawn.z - cur.z)) as f32
    }
}

fn duplicate_delivery_status() -> (Option<usize>, String) {
    if cfg!(feature = "factory") {
        (Some(0), "no_factory_orders_in_sandbox_baseline".to_string())
    } else {
        (None, "factory_feature_disabled".to_string())
    }
}
