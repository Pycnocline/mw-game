//! 走一遍全部机位：传过去，等区块稳定，再对每种配置预热并采样。

use super::args::Plan;
use super::case::Case;
use super::progress::Progress;
use super::report::{Counts, Series};
use super::scenery::build;
use super::stations::{Station, ROUTE};
use super::stats::Sample;
use super::walk;
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::{Renderer, UpscaleMethod};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use std::path::Path;
use std::time::{Duration, Instant};

/// 换配置后先画几帧，让缓存、时域历史和显卡频率稳下来。
pub(super) const WARMUP: usize = 12;
const SETTLE_LIMIT: Duration = Duration::from_secs(300);

struct Bench<'a> {
    game: &'a mut VoxelGame,
    gpu: &'a mut Renderer,
    base: Vec3,
    now: Option<Case>,
}

impl Bench<'_> {
    /// 移动路线按帧号走，其余机位不动。
    fn place(&mut self, s: &Station, frame: usize) {
        let (step, turn) = if s.walk {
            walk::at(frame)
        } else {
            (Vec3::ZERO, 0.)
        };
        let player = self.game.player_mut();
        // 连插值用的上一位置一起换掉，时间步长为零时相机才会跟过去。
        player.teleport(self.base + s.offset + step);
        player.look.yaw = s.yaw.to_radians() + turn;
        player.look.pitch = s.pitch;
    }

    /// 推进到区块生成、光照、网格都空闲。游戏时间步长为零，机位和世界不动。
    fn settle(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + SETTLE_LIMIT;
        let mut calm = 0;
        while calm < 30 {
            if Instant::now() >= deadline {
                return Err("等区块稳定超时".to_string());
            }
            let mut out = self.game.frame(&FrameInput::default(), 0.);
            let quiet = out.meshes.is_empty();
            #[cfg(feature = "lab")]
            crate::lab::chunks(&out, self.game);
            crate::far_view::sync(self.gpu, self.game);
            view::upload(self.gpu, self.game, &mut out);
            let s = self.game.stats();
            let busy = s.generating + s.meshing + s.lighting > 0;
            #[cfg(feature = "lab")]
            let busy = busy || crate::lab::busy();
            calm = if quiet && !busy { calm + 1 } else { 0 };
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn arrive(&mut self, s: &Station) -> Result<(), String> {
        self.place(s, 0);
        self.settle()?;
        if let Some(what) = s.build {
            build(self.game, self.base + s.offset, what)?;
            self.settle()?;
        }
        Ok(())
    }

    fn draw(&mut self, s: &Station, frame: usize, shot: Option<&Path>) -> Result<Sample, String> {
        self.place(s, frame);
        let mut out = self.game.frame(&FrameInput::default(), 0.);
        #[cfg(feature = "lab")]
        crate::lab::chunks(&out, self.game);
        crate::far_view::sync(self.gpu, self.game);
        view::upload(self.gpu, self.game, &mut out);
        let size = self.now.as_ref().map_or([1, 1], |c| c.size);
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0] as f32, size[1] as f32),
            )),
            ..Default::default()
        };
        let view = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            up: Vec3::Y,
            seconds: frame as f32 / 60.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let full = ctx.run_ui(raw, |_| {});
        let redraws = |gpu: &Renderer| gpu.voxel_stats().map_or(0, |v| v.shadow_redraws);
        let before = redraws(self.gpu);
        let start = Instant::now();
        self.gpu.draw(&view, &ctx, full, shot)?;
        let cpu_ms = start.elapsed().as_secs_f32() * 1000.;
        // 做完这一帧再画下一帧，读到的就是这一帧的耗时。
        self.gpu.wait_idle()?;
        Ok(Sample {
            cpu_ms,
            gpu_ms: self.gpu.gpu_ms(),
            passes: self
                .gpu
                .gpu_passes()
                .iter()
                .map(|p| (p.name, p.ms))
                .collect(),
            redrew_shadow: redraws(self.gpu) > before,
        })
    }

    /// 换到这份配置；失败时下次整套重装。
    fn switch(&mut self, case: &Case) -> Result<(), String> {
        let before = self.now.take();
        case.apply(self.gpu, before.as_ref())?;
        self.now = Some(case.clone());
        Ok(())
    }

    fn measure(&mut self, s: &Station, frames: usize) -> Result<Vec<Sample>, String> {
        // 路线首尾相接，预热用末尾那几帧。
        for i in 0..WARMUP {
            self.draw(s, walk::FRAMES - WARMUP + i, None)?;
        }
        (0..frames).map(|i| self.draw(s, i, None)).collect()
    }

    /// 数量统计会拖慢画面，所以采样之后单独画两帧取数。
    fn counts(&mut self, s: &Station, case: &Case) -> Result<Vec<Counts>, String> {
        if !self.gpu.set_gpu_counting(true) {
            return Ok(Vec::new());
        }
        self.draw(s, 0, None)?;
        self.draw(s, 1, None)?;
        let counts = Counts::of(self.gpu, case);
        self.gpu.set_gpu_counting(false);
        Ok(counts)
    }
}

/// 返回各机位各配置的数据，和要写进报告的说明。
pub(super) fn run(
    game: &mut VoxelGame,
    gpu: &mut Renderer,
    plan: &Plan,
    dir: &Path,
) -> Result<(Vec<Series>, Vec<String>), String> {
    let stations: Vec<&Station> = ROUTE
        .iter()
        .filter(|s| plan.only.is_empty() || plan.only.iter().any(|k| k == s.key))
        .collect();
    if stations.is_empty() {
        let known: Vec<_> = ROUTE.iter().map(|s| s.key).collect();
        return Err(format!("没有这个机位，可选：{}", known.join("、")));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("建立目录失败：{e}"))?;
    gpu.time_of_day = 0.45;
    let mut bench = Bench {
        game,
        gpu,
        base: Vec3::ZERO,
        now: None,
    };
    // 先在出生点落稳，再以落脚点为基准摆机位。
    bench.settle()?;
    bench.base = bench.game.player().body.pos;
    let mut series: Vec<Series> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut progress = Progress::new(plan, &stations);
    // 这台机器上开不起来的配置（多半是显存不够最高档），记一笔后跳过，其余照测。
    let mut unusable: Vec<String> = Vec::new();
    for round in 0..plan.rounds {
        for &s in &stations {
            bench.arrive(s)?;
            for case in &plan.cases {
                // 单项开关只比静止画面，移动路线留给完整配置。
                if s.walk && case.off.is_some() {
                    continue;
                }
                let frames = if s.walk { walk::FRAMES } else { plan.samples };
                if unusable.contains(&case.key()) {
                    progress.advance(frames);
                    continue;
                }
                if let Err(why) = bench.switch(case) {
                    notes.push(format!("配置 {} 没能启用，已跳过：{why}", case.key()));
                    unusable.push(case.key());
                    progress.advance(frames);
                    continue;
                }
                let samples = bench.measure(s, frames)?;
                progress.advance(frames);
                if round > 0 {
                    let found = series
                        .iter_mut()
                        .find(|x| x.station == s.key && x.case == *case);
                    if let Some(x) = found {
                        x.rounds.push(samples);
                    }
                    continue;
                }
                let failed = bench.gpu.render_size().1;
                if let Some(why) = failed.filter(|_| case.scale < 1.) {
                    let note = format!("时域超分没有生效，缩小的画面是直接拉伸的：{why}");
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
                if case.own && bench.gpu.upscale_method() != Some(UpscaleMethod::Own) {
                    let note = "自研超分没有生效，带 own 的几行实际用的是别的方式".to_string();
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
                let stats = bench.gpu.voxel_stats().unwrap_or_default();
                let samples_per_pixel = bench.gpu.samples();
                let counts = bench.counts(s, case)?;
                series.push(Series {
                    station: s.key,
                    title: s.title,
                    case: case.clone(),
                    drawn_chunks: stats.drawn_chunks,
                    draw_calls: stats.draw_calls,
                    samples_per_pixel,
                    counts,
                    memory: bench.gpu.gpu_memory().unwrap_or_default(),
                    pages: bench.gpu.chunk_pages().unwrap_or_default(),
                    rounds: vec![samples],
                });
            }
            if round == 0 {
                // 采样之后再截图，读回画面的开销不进数字。
                let shot = dir.join(format!("{}.png", s.key));
                bench.draw(s, 0, Some(&shot))?;
            }
            eprintln!("第 {}/{} 遍，机位 {} 完成", round + 1, plan.rounds, s.title);
        }
    }
    Ok((series, notes))
}
