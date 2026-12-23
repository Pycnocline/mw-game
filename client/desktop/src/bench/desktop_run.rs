//! 桌面端单局基准执行循环（GPU 上传、视锥剔除核对、GpuTimer 与输入到呈现延迟）。

use super::desktop::{DesktopExtra, RunCtx};
use crate::voxel_view as view;
use glam::{Mat4, Vec3};
use mw_play::bench::{
    cache::{copy_dir_recursive, drop_dir_cache, warm_dir_cache, TempDir},
    probe::{all_targets_ready, is_clipping, playable_ready, verify_controls, DT},
    stats::peak_rss_kib,
    EnterSample, RunFailure,
};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::{scene::Frame, voxel::Frustum};
use std::collections::HashSet;
use std::time::Instant;

pub(super) fn run_batch(
    ctx: &mut RunCtx<'_>,
    extra: &mut DesktopExtra,
) -> (Vec<EnterSample>, Vec<RunFailure>) {
    let mut ok = Vec::with_capacity(ctx.cfg.runs);
    let mut fail = Vec::new();
    for i in 0..ctx.cfg.runs {
        match run_one(ctx, extra) {
            Ok(s) => ok.push(s),
            Err(reason) => fail.push(RunFailure {
                run_index: i + 1,
                reason,
            }),
        }
    }
    (ok, fail)
}

fn run_one(rc: &mut RunCtx<'_>, extra: &mut DesktopExtra) -> Result<EnterSample, String> {
    let run_dir = TempDir::create("mw-desk-bench")?;
    let cache_method = match rc.master {
        None => "empty_dir".to_string(),
        Some((src, _, _)) => {
            copy_dir_recursive(src, run_dir.path())?;
            if rc.cold {
                drop_dir_cache(run_dir.path())?
            } else {
                let (files, bytes) = warm_dir_cache(run_dir.path())?;
                format!("warm_page_cache ({files} {bytes} files/bytes)")
            }
        }
    };
    let t0 = Instant::now();
    let mut game = VoxelGame::open_with(
        rc.models,
        Some(run_dir.path().to_path_buf()),
        rc.cfg.seed,
        rc.scfg.clone(),
    )?;
    let _ = view::enable(
        &mut rc.shell.gpu,
        &game.tile_blocks(),
        &game.tile_names(),
        rc.tier,
    )?;
    view::fit_fog(&mut rc.shell.gpu, rc.cfg.radius_h);
    let egui_ctx = rc.shell.gui.egui_ctx().clone();
    let far = (rc.cfg.radius_h as f32 * 16.0 * 1.5).max(220.0);
    let aspect = rc.cfg.resolution[0] as f32 / rc.cfg.resolution[1] as f32;
    let fovy = 2.0 * (0.87 / aspect).clamp(0.54, 0.97).atan();
    let mut non_empty_keys: HashSet<[i32; 3]> = HashSet::new();
    let (mut playable_collision_us, mut playable_us) = (None, None);
    let (mut targets, mut edit_persisted) = (Vec::new(), None);
    loop {
        if t0.elapsed() >= rc.timeout {
            return Err("桌面基准单次超时".to_string());
        }
        let step_t0 = Instant::now();
        let mut out = game.frame(&FrameInput::default(), DT);
        for key in &out.removed {
            non_empty_keys.remove(key);
        }
        for m in &out.meshes {
            if !m.opaque.is_empty() || !m.translucent.is_empty() {
                non_empty_keys.insert(m.key.map(|v| i32::try_from(v).unwrap()));
            }
        }
        view::upload(&mut rc.shell.gpu, &mut game, &mut out);
        view::set_environment(&mut rc.shell.gpu, &out.environment);
        let raw = rc.shell.gui.take_egui_input(&rc.shell.window);
        let full = egui_ctx.run_ui(raw, |_| {});
        let forward = game.player().look.direction();
        let frame = Frame {
            eye: out.camera.eye,
            forward,
            up: Vec3::Y,
            seconds: t0.elapsed().as_secs_f32(),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.0,
            far,
        };
        rc.shell.gpu.draw(&frame, &egui_ctx, full, None)?;
        extra
            .input_to_present_us
            .push(step_t0.elapsed().as_micros() as u64);
        if let Some(ms) = rc.shell.gpu.gpu_ms() {
            extra.gpu_ms_samples_us.push((ms * 1000.0) as u64);
        }
        if is_clipping(&game) {
            extra.clip_events += 1;
        }
        let vp = Mat4::perspective_rh(fovy, aspect, 0.035, far)
            * Mat4::look_to_rh(out.camera.eye.as_vec3(), forward, Vec3::Y);
        let frustum = Frustum::from_view_proj(vp);
        let (uploaded_ok, drawn_ok, uploaded_count) = match rc.shell.gpu.voxels() {
            Some((v, _)) => {
                let keys: Vec<[i32; 3]> = non_empty_keys.iter().copied().collect();
                (
                    keys.iter().all(|&k| v.has_uploaded_chunk(k.map(i64::from))),
                    v.all_drawn_or_culled(
                        &keys.iter().map(|k| k.map(i64::from)).collect::<Vec<_>>(),
                        &frustum,
                    ),
                    v.uploaded_chunk_count(),
                )
            }
            None => (false, false, 0),
        };
        extra.uploaded_peak = extra.uploaded_peak.max(uploaded_count);
        if playable_collision_us.is_none() && playable_ready(&game) && uploaded_ok {
            playable_collision_us = Some(t0.elapsed().as_micros() as u64);
            targets = game.target_chunks();
            if let Some((_, pos, expected)) = rc.master {
                edit_persisted = Some(game.block(pos) == Some(expected));
            }
            verify_controls(&mut game)?;
            playable_us = Some(t0.elapsed().as_micros() as u64);
        }
        if playable_us.is_some() {
            let (ok, loaded, meshed) = all_targets_ready(&game, &targets);
            if ok && game.stream_is_idle() && uploaded_ok && drawn_ok {
                return Ok(EnterSample {
                    playable_collision_us: playable_collision_us.unwrap_or(0),
                    playable_us: playable_us.unwrap_or(0),
                    view_ready_us: t0.elapsed().as_micros() as u64,
                    target_chunks: targets.len(),
                    loaded_chunks: loaded,
                    meshed_chunks: meshed,
                    queue_peaks: game.stream_timings().queue_peaks,
                    peak_rss_kib: peak_rss_kib(),
                    cache_method,
                    edit_persisted,
                });
            }
        }
    }
}
