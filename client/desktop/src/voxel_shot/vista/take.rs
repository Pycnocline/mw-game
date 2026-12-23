//! 按机位把一种画质拍完：先走动，再站定。

use glam::Vec3;
use mw_graphics::framegen::Extrapolator;
use mw_graphics::Renderer;
use mw_play::VistaView;
use mw_scene::scene::{Cube, Frame};
use std::path::{Path, PathBuf};

/// 走动时每帧横移多少格、转多少度。
const STRIDE: (f32, f32) = (0.06, 0.12);

/// 走动时每帧转多少度。
fn turn() -> f32 {
    let set = std::env::var("MW_TURN").ok().and_then(|v| v.parse().ok());
    set.unwrap_or(STRIDE.1)
}
/// 走动时最后存这么多帧。
const KEPT: u32 = 4;
/// 静止时先画这么多帧，历史攒满。
pub const SETTLED: u32 = 64;

/// `MW_TILT` 把镜头再抬高这么多度，负数是下压；不设就是机位原样。
fn tilt() -> f32 {
    let set = std::env::var("MW_TILT").ok().and_then(|v| v.parse().ok());
    set.unwrap_or(0.)
}

/// 在文件名和扩展名之间插一段。
pub fn tagged(path: &Path, tag: &str) -> PathBuf {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}{tag}.png"))
}

/// 用一种画质拍完：先走动（可选），再站定拍一张。
pub fn take(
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
        let generate = temporal && std::env::var_os("MW_FRAMEGEN").is_some();
        if generate {
            gpu.set_frame_generator(|device| Box::new(Extrapolator::new(device)))?;
        }
        walk(gpu, (at, cubes), size, (first, 0.), path, "")?;
        if generate {
            gpu.remove_frame_generator();
            walk(gpu, (at, cubes), size, (first, 0.5), path, "-true")?;
        }
    }
    // 离屏时只有要存图才真的画，所以热身的几帧也存，随后被盖掉。
    // 时域放大要攒够样本，静止多画几帧；别的画法一帧就够。
    for ahead in (1..=if temporal { SETTLED } else { 0 }).rev() {
        draw(gpu, (at, cubes), size, (0., ahead as f32), path)?;
    }
    draw(gpu, (at, cubes), size, (0., 0.), path)
}

/// 走最后 `first` 帧，存下末尾几张，文件名后面加 `tag`；整条路往前挪 `shift` 帧。
/// 装着生成器时推算的画面也存。
fn walk(
    gpu: &mut Renderer,
    (at, cubes): (&VistaView, &[Cube]),
    size: [u32; 2],
    (first, shift): (u32, f32),
    path: &Path,
    tag: &str,
) -> Result<(), String> {
    for left in (0..=first).rev() {
        let file = tagged(path, &format!("-{left}{tag}"));
        let kept = left < KEPT;
        let ahead = (SETTLED + 1 + left) as f32 - shift;
        let save = if kept { &file } else { path };
        draw(gpu, (at, cubes), size, (left as f32 - shift, ahead), save)?;
        if kept && gpu.generating() {
            gpu.save_generated(&tagged(path, &format!("-{left}-made")))?;
        }
    }
    Ok(())
}

/// 离机位还有 `left` 帧、离最后一张还有 `ahead` 帧时的镜头。风一直在吹，最后一张总在第 0 秒。
pub fn camera<'a>(at: &VistaView, cubes: &'a [Cube], (left, ahead): (f32, f32)) -> Frame<'a> {
    let look = mw_player::Look {
        yaw: (at.yaw - turn() * left).to_radians(),
        pitch: (at.pitch + tilt()).to_radians(),
    };
    let forward = look.direction();
    let side = forward.cross(Vec3::Y).normalize();
    Frame {
        eye: (Vec3::from(at.eye) - side * STRIDE.0 * left).into(),
        forward,
        up: Vec3::Y,
        seconds: ahead / -60.,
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
    moment: (f32, f32),
    save: &Path,
) -> Result<(), String> {
    render(gpu, &camera(at, cubes, moment), size, save)
}

pub fn render(
    gpu: &mut Renderer,
    frame: &Frame<'_>,
    size: [u32; 2],
    save: &Path,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    let points = egui::vec2(size[0] as f32, size[1] as f32);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    let full = ctx.run_ui(raw, |_| {});
    gpu.draw(frame, &ctx, full, Some(save))
}
