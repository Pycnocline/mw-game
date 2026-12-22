//! 光影验收景观的截图：载入 `mw-showcase --vista` 生成的存档，按景观自带的机位拍一张。
//!
//! 存档目录名就是景观标识。`MW_SIZE=宽x高` 改画面大小，默认 1920x1080。
//! `MW_UPSCALE=own:67` 用自研的时域放大、每边按 67% 绘制，`general` 是通用的，比例 100 只抗锯齿；
//! 逗号隔开几种就各拍一遍，文件名后面加上算法和比例。
//! `MW_STEPS=24` 先平移加转头走这么多帧再到机位，最后四帧各存一张（`路径-3.png` 到 `路径-0.png`），看移动时的画质；
//! 站定后再拍 `路径.png`。`MW_CARTS=3` 先让世界接着运转，等厂房里同时有这么多辆搬运车在跑（最多一分钟）。

use super::view;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_play::{Vista, VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::{mood::Mood, rain::RainCover};
use mw_stream::{LodRing, StreamConfig};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 等区块加载完的上限；视距比平常远得多。
const LOAD_LIMIT: Duration = Duration::from_secs(900);
/// 连续这么多帧没有新网格才算加载完。
const CALM: u32 = 30;
/// 一辆搬运车画成几块。
const PER_CART: usize = 5;
/// 能不能淋到雨每帧只算几行，拍之前先把一圈都算完。
const RAIN_WARM: usize = 8;

fn size() -> Result<[u32; 2], String> {
    let Ok(text) = std::env::var("MW_SIZE") else {
        return Ok([1920, 1080]);
    };
    text.split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or_else(|| format!("MW_SIZE 的格式应为 宽x高：{text}"))
}

/// 走动时每帧横移多少格、转多少度。
const STRIDE: (f32, f32) = (0.06, 0.12);
/// 走动时最后存这么多帧。
const KEPT: u32 = 4;
/// 静止时先画这么多帧，历史攒满。
const SETTLED: u32 = 64;

/// `MW_UPSCALE` 里的一项：算法名加每边的百分比。
fn quality(text: &str) -> Result<Quality, String> {
    let (name, scale) = text.split_once(':').unwrap_or((text, "100"));
    let method = match name {
        "own" => UpscaleMethod::Own,
        "general" => UpscaleMethod::General,
        _ => return Err(format!("MW_UPSCALE 的算法应为 own 或 general：{name}")),
    };
    let percent: f32 = scale.parse().map_err(|_| "MW_UPSCALE 的比例要是数字")?;
    Ok(Quality {
        scale: percent / 100.,
        temporal: true,
        sharpness: 0.,
        method,
    })
}

/// 定住玩家和时刻，直到视距内的区块都画得出来。
fn load(game: &mut VoxelGame, gpu: &mut Renderer, at: &VistaView) -> Result<(), String> {
    let deadline = Instant::now() + LOAD_LIMIT;
    let mut calm = 0;
    while calm < CALM {
        if Instant::now() > deadline {
            return Err("景观迟迟没有加载完".into());
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0 || !out.meshes.is_empty();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
    // 挑光照时临时换个时刻看，不改机位。
    let hours = std::env::var("MW_HOURS").ok().and_then(|v| v.parse().ok());
    game.set_time_hours(hours.unwrap_or(at.hours));
    game.set_weather(at.weather).map(drop)
}

pub fn run(path: &Path, world: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let slug = world.file_name().unwrap_or_default().to_string_lossy();
    let vista = Vista::ALL
        .into_iter()
        .find(|v| v.slug() == slug)
        .ok_or_else(|| format!("{} 不是景观存档", world.display()))?;
    if !world.is_dir() {
        return Err(format!("没有存档目录 {}", world.display()));
    }
    shoot(path, world, &vista.view(), false, compat, tier)
}

/// 载入存档 `world`，按机位 `at` 拍一张到 `path`；`fly` 先把玩家送到机位，区块以那里为中心加载。
pub fn shoot(
    path: &Path,
    world: &Path,
    at: &VistaView,
    fly: bool,
    compat: bool,
    tier: Tier,
) -> Result<(), String> {
    let size = size()?;
    let mut gpu = Renderer::offscreen(size, compat)?;
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    gpu.set_depth_blur(std::env::var_os("MW_BLUR").is_some());
    let cfg = StreamConfig {
        radius_h: at.chunks.0,
        radius_v: at.chunks.1,
        lod: vec![LodRing { from: 12, step: 2 }, LodRing { from: 22, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, Some(world.to_path_buf()), 1, cfg)?;
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    // 只读：不让截图把推进过的时刻写回存档。
    game.set_manual_autosave(true);
    game.set_time_frozen(true);
    if fly {
        game.allow_flight(true);
        game.set_flying(true);
        game.teleport(Vec3::from(at.eye));
    }
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, at.chunks.0);
    load(&mut game, &mut gpu, at)?;
    // 最高档的远景在后台线程算，等它到了再拍。
    crate::far_view::ready(&mut gpu, &game);
    let eye = Vec3::from(at.eye);
    let mut weather = view::WeatherView::default();
    for _ in 0..RAIN_WARM {
        weather.update(&mut gpu, &game, eye, 0.);
    }
    if let Some(sky) = gpu.voxels().and_then(|(v, _)| v.sky_override.as_mut()) {
        let [dust, heaps, veils] = at.mood;
        sky.mood = Mood { dust, heaps, veils };
    }
    view::set_submerged(&mut gpu, &game, eye);
    if at.dry {
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.set_rain(0., &RainCover::default());
        }
    }
    let steps = std::env::var("MW_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let wanted = std::env::var("MW_CARTS").ok();
    let wanted = wanted.and_then(|v| v.parse().ok()).unwrap_or(0);
    for _ in 0..3_600 {
        if carts(&game).len() >= wanted * PER_CART {
            break;
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(&mut gpu, &mut game, &mut out);
    }
    let cubes = carts(&game);
    // 机器造型、掉落物和生物也定格在这一刻。
    let last = camera(at, &cubes, (0., 0));
    crate::moving::Moving::default().draw(&mut gpu, &mut game, &[], &last);
    let mut shoot = |quality: Quality, tag: &str| {
        gpu.set_quality(quality);
        take(
            &mut gpu,
            (at, &cubes),
            size,
            steps,
            quality.temporal,
            &tagged(path, tag),
        )
    };
    match std::env::var("MW_UPSCALE") {
        Ok(list) if list.contains(',') => list
            .split(',')
            .try_for_each(|t| shoot(quality(t)?, &format!("-{}", t.replace(':', "-")))),
        Ok(one) => shoot(quality(&one)?, ""),
        Err(_) => shoot(Quality::default(), ""),
    }
}

/// `MW_TILT` 把镜头再抬高这么多度，负数是下压；不设就是机位原样。
fn tilt() -> f32 {
    let set = std::env::var("MW_TILT").ok().and_then(|v| v.parse().ok());
    set.unwrap_or(0.)
}

/// 在文件名和扩展名之间插一段。
fn tagged(path: &Path, tag: &str) -> PathBuf {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}{tag}.png"))
}

/// 厂房里正在跑的搬运车，照定格那一刻的位置画。
#[cfg(feature = "factory")]
fn carts(game: &VoxelGame) -> Vec<Cube> {
    crate::cart_cubes::cart_cubes(&game.carts())
}

#[cfg(not(feature = "factory"))]
fn carts(_: &VoxelGame) -> Vec<Cube> {
    Vec::new()
}

/// 用一种画质拍完：先走动（可选），再站定拍一张。
fn take(
    gpu: &mut Renderer,
    (at, cubes): (&VistaView, &[Cube]),
    size: [u32; 2],
    steps: u32,
    temporal: bool,
    path: &Path,
) -> Result<(), String> {
    if steps > 0 {
        // 不带历史的画法只画要存的那几帧。
        let first = if temporal { steps } else { KEPT - 1 };
        for left in (0..=first).rev() {
            let file = tagged(path, &format!("-{left}"));
            draw(
                gpu,
                (at, cubes),
                size,
                (left as f32, SETTLED + 1 + left),
                if left < KEPT { &file } else { path },
            )?;
        }
    }
    // 离屏时只有要存图才真的画，所以热身的几帧也存，随后被盖掉。
    // 时域放大要攒够样本，静止多画几帧；别的画法一帧就够。
    for ahead in (1..=if temporal { SETTLED } else { 0 }).rev() {
        draw(gpu, (at, cubes), size, (0., ahead), path)?;
    }
    draw(gpu, (at, cubes), size, (0., 0), path)
}

/// 离机位还有 `left` 帧、离最后一张还有 `ahead` 帧时的镜头。风一直在吹，最后一张总在第 0 秒。
fn camera<'a>(at: &VistaView, cubes: &'a [Cube], (left, ahead): (f32, u32)) -> Frame<'a> {
    let look = mw_player::Look {
        yaw: (at.yaw - STRIDE.1 * left).to_radians(),
        pitch: (at.pitch + tilt()).to_radians(),
    };
    let forward = look.direction();
    let side = forward.cross(Vec3::Y).normalize();
    Frame {
        eye: Vec3::from(at.eye) - side * STRIDE.0 * left,
        forward,
        up: Vec3::Y,
        seconds: ahead as f32 / -60.,
        landscape: &[],
        structures: cubes,
        revision: 1,
        moving: &[],
        fov: 0.,
        // 远裁剪面放到视距四角之外，远山才画得出来。
        far: at.chunks.0 as f32 * 16. * 1.5,
    }
}

/// 画 `moment` 那一刻的画面，见 [`camera`]。
fn draw(
    gpu: &mut Renderer,
    (at, cubes): (&VistaView, &[Cube]),
    size: [u32; 2],
    moment: (f32, u32),
    save: &Path,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    let points = egui::vec2(size[0] as f32, size[1] as f32);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    let frame = camera(at, cubes, moment);
    let full = ctx.run_ui(raw, |_| {});
    gpu.draw(&frame, &ctx, full, Some(save))
}
