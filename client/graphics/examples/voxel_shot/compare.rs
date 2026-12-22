//! 各种画质设置与四倍边长超采样参考图的差距，静止、移动和切镜头三种情形。
//! 用法：cargo run --release -p mw-graphics --example voxel_shot -- --compare 输出目录 [base|high] [窗口高度，默认 540]
//! 每行给出信噪比（dB，越高越接近参考图），并把最后一帧存成 PNG。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::path::Path;

use crate::world;

/// 参考图每条边放大几倍。
const SUPER: u32 = 4;
const FRAMES: u32 = 40;

#[derive(Clone, Copy, PartialEq)]
enum Shot {
    Still,
    /// 镜头平移加转动，方块和模型横穿画面。
    Moving,
    /// 最后一帧才切到目标机位。
    Cut,
}

fn renderer(size: [u32; 2], tier: Tier) -> Result<Renderer, String> {
    let mut r = Renderer::offscreen(size, false)?;
    r.enable_voxels(&world::tiles(), &ShaderPack::load(None, tier))?;
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &world::chunks());
    Ok(r)
}

/// 倒数第 `left` 帧。0 是用来比较的那一帧，各情形的最后一帧机位相同。
fn draw(r: &mut Renderer, shot: Shot, left: u32, out: &Path) -> Result<(), String> {
    let t = if shot == Shot::Still { 0. } else { left as f32 };
    let mut eye = Vec3::new(4., 14., -6.) - Vec3::new(0.08, 0., 0.03) * t;
    if shot == Shot::Cut && left > 0 {
        eye = Vec3::new(44., 20., 50.);
    }
    let target = Vec3::new(24. + 0.05 * t, 7., 20.);
    let along = 12. - 0.12 * t;
    let cube = |x: f32, color| Cube {
        center: [x, 13., 4.],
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
        eye,
        forward: (target - eye).normalize(),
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

fn load(path: &Path) -> (Vec<u8>, [usize; 2]) {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let channels = data.len() / (info.width * info.height) as usize;
    let rgb = data.chunks(channels).flat_map(|p| [p[0], p[1], p[2]]);
    (rgb.collect(), [info.width as usize, info.height as usize])
}

/// 把参考图按块平均缩回窗口尺寸。
fn shrink((big, [w, h]): (Vec<u8>, [usize; 2])) -> Vec<f32> {
    let k = SUPER as usize;
    let (sw, sh) = (w / k, h / k);
    let mut out = vec![0f32; sw * sh * 3];
    for y in 0..sh * k {
        for x in 0..sw * k {
            for c in 0..3 {
                out[(y / k * sw + x / k) * 3 + c] += f32::from(big[(y * w + x) * 3 + c]);
            }
        }
    }
    out.iter_mut().for_each(|v| *v /= (k * k) as f32);
    out
}

fn psnr(want: &[f32], got: &[u8]) -> f32 {
    let sum: f64 = want
        .iter()
        .zip(got)
        .map(|(a, b)| f64::from(a - f32::from(*b)).powi(2))
        .sum();
    (10. * (255f64.powi(2) / (sum / want.len() as f64)).log10()) as f32
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let dir = std::path::PathBuf::from(args.next().ok_or("缺输出目录")?);
    let tier = match args.next().as_deref() {
        Some("high") => Tier::High,
        _ => Tier::Baseline,
    };
    let height: u32 = match args.next() {
        Some(h) => h.parse().map_err(|_| "窗口高度要是整数")?,
        None => 540,
    };
    let size = [height * 16 / 9, height];
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let shot_of = |r: &mut Renderer, shot, name: &str| {
        let path = dir.join(name);
        draw(r, shot, 0, &path).map(|()| load(&path))
    };
    let mut big = renderer(size.map(|v| v * SUPER), tier)?;
    let quality = |scale, temporal| Quality {
        scale,
        temporal,
        sharpness: 0.,
        ..Quality::default()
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
    ];
    let mut want = Vec::new();
    for (name, shot) in shots {
        let full = shot_of(&mut big, shot, &format!("reference-{name}.png"))?;
        want.push(shrink(full));
    }
    drop(big);
    let mut r = renderer(size, tier)?;
    for (mode, q) in modes {
        r.set_quality(q);
        for ((name, shot), want) in shots.iter().zip(&want) {
            for left in (1..=if q.temporal { FRAMES } else { 0 }).rev() {
                draw(&mut r, *shot, left, &dir.join("warmup.png"))?;
            }
            let (got, _) = shot_of(&mut r, *shot, &format!("{mode}-{name}.png"))?;
            let (drawn, problem) = r.render_size();
            let note = problem.unwrap_or("");
            println!(
                "{mode:14} {name:7} {:5.2} dB  {}×{} {note}",
                psnr(want, &got),
                drawn[0],
                drawn[1]
            );
        }
    }
    Ok(())
}
