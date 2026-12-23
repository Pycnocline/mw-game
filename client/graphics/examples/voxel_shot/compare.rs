//! 各种画质设置与四倍边长超采样参考图的差距。
//! 用法：cargo run --release -p mw-graphics --example voxel_shot -- --compare 输出目录 [base|low|high|linear] [窗口高度，默认 540] [own]
//! 末尾加 `own` 用自研的时域放大，否则用通用的。
//! `linear` 是高档加光晕，场景走线性亮度。四种情形：静止、移动、切镜头、物体横穿而镜头不动。
//! 每行给出信噪比（dB，越高越接近参考图）、细节（1 最好）、闪烁、爬动和拖影（越小越好），
//! 含义见 [`crate::measure`]；最后一帧存成 PNG。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::path::Path;

use crate::measure::{self, Image};
use crate::world;

/// 参考图每条边放大几倍。
const SUPER: u32 = 4;
const FRAMES: u32 = 40;
/// 静止时量最后这么多帧的闪烁；是抖动周期 8 的整数倍。
const WATCHED: u32 = 16;
/// 移动时看最后这么多帧抖不抖。
const TRACKED: u32 = 4;
/// 物体前几帧经过的地方要看有没有拖影。
const PASSED: u32 = 12;

#[derive(Clone, Copy, PartialEq)]
enum Shot {
    Still,
    /// 镜头平移加转动，方块和模型横穿画面。
    Moving,
    /// 最后一帧才切到目标机位。
    Cut,
    /// 镜头不动，方块和模型横穿画面。
    Passing,
}

fn renderer(size: [u32; 2], (tier, glow): (Tier, bool)) -> Result<Renderer, String> {
    let mut r = Renderer::offscreen(size, false)?;
    r.set_glow(glow)?;
    r.enable_voxels(&world::tiles(), &ShaderPack::load(None, tier))?;
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &world::chunks());
    Ok(r)
}

/// 倒数第 `left` 帧。0 是用来比较的那一帧，各情形的最后一帧机位相同。
fn draw(r: &mut Renderer, shot: Shot, left: u32, out: &Path) -> Result<(), String> {
    let t = if shot == Shot::Still { 0. } else { left as f32 };
    // 镜头走过的路，物体走的另算。
    let walked = if shot == Shot::Passing { 0. } else { t };
    let mut eye = Vec3::new(4., 14., -6.) - Vec3::new(0.08, 0., 0.03) * walked;
    if shot == Shot::Cut && left > 0 {
        eye = Vec3::new(44., 20., 50.);
    }
    let target = Vec3::new(24. + 0.05 * walked, 7., 20.);
    let along = 12. - 0.12 * t;
    let cube = |x: f32, color| Cube {
        center: [x.into(), 13., 4.],
        size: [1.; 3],
        color,
        glow: 0.1,
    };
    let moving = [cube(along, 0xe9954e), cube(along + 3., 0x2a9995)];
    // 借一块地形当生物：同样的顶点整体平移。
    let mut body = ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: MeshPart::default(),
        ..Default::default()
    };
    let source = &world::chunks()[0].opaque;
    body.opaque.vertices = source.vertices[..240].to_vec();
    body.opaque.indices = source.indices[..360].to_vec();
    for v in &mut body.opaque.vertices {
        v.pos[0] = v.pos[0] * 0.5 + along - 4.;
        v.pos[1] = v.pos[1] * 0.5 + 11.;
    }
    let (v, device) = r.voxels().unwrap();
    v.set_dynamic(device, &[body]);
    let frame = Frame {
        eye: eye.into(),
        forward: (target - eye).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &moving,
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(out))
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let dir = std::path::PathBuf::from(args.next().ok_or("缺输出目录")?);
    let tier = match args.next().as_deref() {
        Some("low") => (Tier::Low, false),
        Some("high") => (Tier::High, false),
        Some("linear") => (Tier::High, true),
        _ => (Tier::Baseline, false),
    };
    let height: u32 = match args.next() {
        Some(h) => h.parse().map_err(|_| "窗口高度要是整数")?,
        None => 540,
    };
    let method = match args.next().as_deref() {
        Some("own") => UpscaleMethod::Own,
        _ => UpscaleMethod::General,
    };
    let size = [height * 16 / 9, height];
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let take = |r: &mut Renderer, shot, left, name: &str| {
        let path = dir.join(name);
        draw(r, shot, left, &path).map(|()| measure::load(&path))
    };
    let mut big = renderer(size.map(|v| v * SUPER), tier)?;
    let quality = |scale, temporal| Quality {
        scale,
        temporal,
        sharpness: 0.,
        method,
    };
    let modes = [
        ("native", quality(1., false)),
        ("half", quality(0.5, false)),
        ("half-up", quality(0.5, true)),
        ("two-thirds-up", quality(0.667, true)),
        ("native-up", quality(1., true)),
    ];
    let shots = [
        ("still", Shot::Still),
        ("moving", Shot::Moving),
        ("cut", Shot::Cut),
        ("passing", Shot::Passing),
    ];
    let mut want = Vec::new();
    for (name, shot) in shots {
        let full = take(&mut big, shot, 0, &format!("reference-{name}.png"))?;
        want.push(full.shrink(SUPER as usize));
    }
    let mut path = Vec::new();
    for left in (1..TRACKED).rev() {
        let full = take(
            &mut big,
            Shot::Moving,
            left,
            &format!("reference-moving-{left}.png"),
        )?;
        path.push(full.shrink(SUPER as usize));
    }
    drop(big);
    let mut r = renderer(size, tier)?;
    // 不带历史的画面，用来找物体刚离开的地方。
    let mut passed: Vec<Image> = Vec::new();
    for left in (0..=PASSED).rev() {
        passed.push(take(&mut r, Shot::Passing, left, "warmup.png")?);
    }
    let now = passed.pop().ok_or("没有画面")?;
    for (mode, q) in modes {
        r.set_quality(q);
        for ((name, shot), want) in shots.iter().zip(&want) {
            let mut watched = Vec::new();
            let mut trail = Vec::new();
            for left in (1..=if q.temporal { FRAMES } else { 0 }).rev() {
                let image = take(&mut r, *shot, left, "warmup.png")?;
                let last = match shot {
                    Shot::Still => WATCHED,
                    Shot::Moving => TRACKED,
                    _ => 0,
                };
                if left < last {
                    watched.push(image.luma());
                    trail.push(image);
                }
            }
            let got = take(&mut r, *shot, 0, &format!("{mode}-{name}.png"))?;
            let (drawn, problem) = r.render_size();
            // 移动时每一帧的抖动位置不同，看最后几帧的平均，单独一帧靠运气。
            let mut near = vec![measure::psnr(want, &got)];
            if *shot == Shot::Moving {
                near.extend(path.iter().zip(&trail).map(|(w, g)| measure::psnr(w, g)));
            }
            let mut line = format!(
                "{mode:14} {name:7} {:5.2} dB  细节 {:4.2}  {}×{}",
                near.iter().sum::<f32>() / near.len() as f32,
                measure::detail(want, &got),
                drawn[0],
                drawn[1]
            );
            if *shot == Shot::Moving && q.temporal {
                watched.push(got.luma());
                let mut wanted: Vec<_> = path.iter().map(Image::luma).collect();
                wanted.push(want.luma());
                line += &format!("  爬动 {:.2}", measure::crawl(&wanted, &watched));
            } else if !watched.is_empty() {
                watched.push(got.luma());
                let [mean, top] = measure::flicker(&watched);
                line += &format!("  闪烁 {mean:.3}，最闪处 {top:.2}");
            }
            if *shot == Shot::Passing {
                let ghost = measure::ghost(want, &got, &passed, &now);
                line += &format!("  拖影 {ghost:.2}");
            }
            println!("{line} {}", problem.unwrap_or(""));
        }
    }
    let _ = std::fs::remove_file(dir.join("warmup.png"));
    Ok(())
}
