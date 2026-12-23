//! `--frame-bench 目录`：无窗口、固定机位、固定界面的帧阶段基准。
//!
//! 只量主线程为一帧画面付的 CPU 时间：区块剔除、排序、批计划、写缓冲、命令记录，
//! 以及界面布局、网格化、上传、记录。世界加载完后不再推进，相机按写死的轨迹走，
//! 每帧等显卡做完再开始下一帧，相邻两帧互不干扰。结果写成 `frame-bench.md`，
//! 每组另存三张图，供两个版本逐像素对比。
//!
//! 环境变量：`MW_BENCH_WORLD` 存档目录（在副本上打开；没有就用种子 2026 的新世界）、
//! `MW_BENCH_AT` 机位 `x,y,z`、`MW_BENCH_RADIUS` 水平视距（默认 12）、
//! `MW_BENCH_FRAMES` 每轮帧数（默认 300）、`MW_BENCH_ROUNDS` 轮数（默认 5）、
//! `MW_BENCH_SIZE` 界面大小 `宽,高`（默认 1600,1000）、`MW_BENCH_RATIO` 像素与界面点数之比
//! （默认 1；没有显卡时调到 0.25，软件光栅化少占处理器，界面图形数量不变）。

use crate::{overlay::Overlay, survival::Mode, voxel_ui::VoxelUi, voxel_view as view};
use glam::{Mat3, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::{scene::Frame, voxel::ChunkMesh};
use mw_stream::StreamConfig;
use std::path::Path;
use std::time::{Duration, Instant};

mod cases;
mod report;
use cases::{Motion, Panel, CASES};
use report::Samples;

fn number(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn list(name: &str) -> Option<Vec<f32>> {
    let text = std::env::var(name).ok()?;
    text.split(',').map(|n| n.trim().parse().ok()).collect()
}

struct Rig {
    game: VoxelGame,
    vui: VoxelUi,
    gpu: Renderer,
    overlay: Overlay,
    ctx: egui::Context,
    /// 界面点数。
    size: [f32; 2],
    ratio: f32,
    eye: Vec3,
    /// 每帧重传用的网格，离相机最近的几块。
    near: Vec<ChunkMesh>,
}

impl Rig {
    fn open(compat: bool, tier: Tier, world: Option<&Path>) -> Result<Self, String> {
        let size = list("MW_BENCH_SIZE")
            .filter(|v| v.len() == 2)
            .map_or([1600., 1000.], |v| [v[0], v[1]]);
        let ratio = list("MW_BENCH_RATIO").map_or(1., |v| v[0]);
        let mut gpu = Renderer::offscreen(size.map(|v| (v * ratio) as u32), compat)?;
        gpu.keep_offscreen_target();
        let radius_h = number("MW_BENCH_RADIUS", 12) as i32;
        let cfg = StreamConfig {
            radius_h,
            lod: mw_stream::rings_for(radius_h, 10),
            threads: 2,
            ..StreamConfig::default()
        };
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let mut game = VoxelGame::open_with(&models, world.map(Path::to_path_buf), 2026, cfg)?;
        // 正午并停住时钟：画面看得清，前后两次运行也落在同一时刻。
        game.set_time_hours(12.);
        game.set_time_frozen(true);
        view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)?;
        view::fit_fog(&mut gpu, radius_h);
        let at = list("MW_BENCH_AT").filter(|v| v.len() == 3);
        if let Some(at) = &at {
            game.player_mut().body.can_fly = true;
            game.player_mut().body.flying = true;
            game.teleport(Vec3::new(at[0], at[1], at[2]));
        }
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let mut rig = Self {
            vui: VoxelUi::in_world(&game)?,
            overlay: Overlay::new(None),
            game,
            gpu,
            ctx,
            size,
            ratio,
            eye: Vec3::ZERO,
            near: Vec::new(),
        };
        rig.settle()?;
        Ok(rig)
    }

    /// 以零游戏时间等区块、光照和网格全部交付。
    fn settle(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(300);
        let mut calm = 0;
        let mut meshes = std::collections::BTreeMap::new();
        while calm < 20 {
            if Instant::now() > deadline {
                return Err("等待区块加载超时".into());
            }
            let out = self.game.frame(&FrameInput::default(), 0.);
            for key in &out.removed {
                meshes.remove(&key.map(i64::from));
            }
            meshes.extend(out.meshes.iter().map(|m| (m.key, m.clone())));
            view::set_environment(&mut self.gpu, &out.environment);
            self.eye = out.camera.eye.as_vec3();
            let idle = self.game.stream_is_idle() && !self.game.teleporting();
            calm = if idle { calm + 1 } else { 0 };
            std::thread::sleep(Duration::from_millis(2));
        }
        // 按坐标顺序一次传完：每次运行的缓冲分页相同，画面才能逐像素对比。
        if let Some((voxels, device)) = self.gpu.voxels() {
            for mesh in meshes.values() {
                voxels.upload(device, std::slice::from_ref(mesh));
            }
        }
        let centre = |k: [i64; 3]| Vec3::from(k.map(|v| (v * 16 + 8) as f32));
        let mut all: Vec<_> = meshes
            .into_values()
            .filter(|m| !m.opaque.is_empty())
            .collect();
        all.sort_by(|a, b| {
            let d = |m: &ChunkMesh| centre(m.key).distance_squared(self.eye);
            d(a).total_cmp(&d(b)).then(a.key.cmp(&b.key))
        });
        all.truncate(8);
        self.near = all;
        for _ in 0..40 {
            self.overlay.update(&self.game, 0., 0., false);
        }
        Ok(())
    }

    fn set_panel(&mut self, panel: Panel) {
        let open = !matches!(self.vui.ui.ui.screen, mw_ui::Screen::Hud);
        if open != (panel == Panel::Inventory) {
            let key = if open {
                mw_ui::Key::Escape
            } else {
                mw_ui::Key::Inventory
            };
            self.vui.ui.push_events([mw_ui::UiEvent::Key(key)]);
        }
        self.overlay.debug = panel == Panel::Debug;
    }

    /// 画一帧；`file` 有值时另存成图，不计入样本。
    fn frame(
        &mut self,
        case: (Motion, Panel),
        i: usize,
        file: Option<&Path>,
        samples: Option<&mut Samples>,
    ) -> Result<(), String> {
        let (motion, panel) = case;
        let t = i as f32;
        let yaw = match motion {
            Motion::Still | Motion::Edit => 0.,
            Motion::Turn => t * 0.5f32.to_radians(),
            Motion::Walk => t * 0.05f32.to_radians(),
        };
        let forward = Mat3::from_rotation_y(-yaw) * Vec3::new(0., -0.12, -1.).normalize();
        let walked = if motion == Motion::Walk { t * 0.1 } else { 0. };
        let eye = self.eye + Vec3::new(0.3, 0., -1.) * walked;
        if motion == Motion::Edit && !self.near.is_empty() {
            let n = i % self.near.len();
            self.near[n].revision += 1 << 32;
            if let Some((voxels, device)) = self.gpu.voxels() {
                voxels.upload(device, &self.near[n..=n]);
            }
        }
        let perf = ("Immediate", 4.2, None);
        let mut hud = crate::voxel_app::hud_info(&self.game, &self.vui.ui, None, perf);
        if matches!(panel, Panel::Moving | Panel::Debug) {
            (hud.pos, hud.yaw) = (eye.as_dvec3(), yaw);
        }
        // 累计建网格次数随加载快慢变，固定住才能逐像素对比。
        hud.meshes = 0;
        hud.fps_line = Some(format!("{:.0} FPS", hud.fps));
        hud.fps = 240.;
        hud.prompt_hint = Some("E 背包  ·  Esc 菜单".into());
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::from(self.size),
            )),
            time: Some(f64::from(t) / 60.),
            ..Default::default()
        };
        let viewport = raw.viewports.entry(raw.viewport_id).or_default();
        viewport.native_pixels_per_point = Some(self.ratio);
        let frame = Frame {
            eye: eye.into(),
            forward,
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let overlay = &self.overlay;
        let t0 = Instant::now();
        let full = self
            .vui
            .run(&mut self.game, &self.ctx, raw, &|c| overlay.draw(c, &hud));
        let layout = t0.elapsed();
        self.gpu.draw(&frame, &self.ctx, full, file)?;
        if let Some(samples) = samples {
            samples.push(layout, self.gpu.draw_times());
        }
        self.gpu.wait_idle()
    }
}

pub fn run(dir: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (frames, rounds) = (
        number("MW_BENCH_FRAMES", 300).max(1),
        number("MW_BENCH_ROUNDS", 5).max(1),
    );
    let source = std::env::var_os("MW_BENCH_WORLD");
    let copy = mw_play::bench::cache::TempDir::create("mw-frame-bench")?;
    if let Some(src) = &source {
        mw_play::bench::cache::copy_dir_recursive(Path::new(src), copy.path())?;
    }
    let mut rig = Rig::open(compat, tier, source.as_ref().map(|_| copy.path()))?;
    rig.vui.ui.set_mode(Mode::Survival);
    rig.vui.ui.clear_inventory();
    for (item, count) in [
        ("stone", 64),
        ("plank", 40),
        ("iron_ingot", 12),
        ("coal", 8),
    ] {
        rig.vui.ui.give(item, count)?;
    }
    let mut text = report::header(&rig.gpu, (rig.size, rig.ratio), rig.eye, frames, rounds);
    for (name, motion, panel) in CASES {
        rig.set_panel(panel);
        let case = (motion, panel);
        let mut all = Vec::with_capacity(rounds);
        for _ in 0..rounds {
            // 每轮先走十帧，让界面排好版、缓冲涨到位。
            for i in 0..10 {
                rig.frame(case, i, None, None)?;
            }
            let mut samples = Samples::default();
            for i in 0..frames {
                rig.frame(case, i, None, Some(&mut samples))?;
            }
            all.push(samples);
        }
        text += &report::rows(name, rig.gpu.voxel_stats(), &all);
        for i in [0, frames / 2, frames - 1] {
            rig.frame(case, i.saturating_sub(1), None, None)?;
            let file = dir.join(format!("{name}-{i}.png"));
            rig.frame(case, i, Some(&file), None)?;
        }
    }
    std::fs::write(dir.join("frame-bench.md"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}
