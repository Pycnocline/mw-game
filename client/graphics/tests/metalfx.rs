//! macOS 原生 MetalFX 实机 GPU 测试：诊断字段、时域收敛、HDR/SDR、锐化、空域回退与插帧。
use glam::Vec3;
use mw_graphics::framegen::{Extrapolator, FrameGenerator, MetalFxInterpolator};
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_scene::scene::{Cube, Frame};
use std::path::{Path, PathBuf};
use std::time::Instant;

const SIZE: [u32; 2] = [512, 288];

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(tag: &str) -> Dir {
    let dir = std::env::temp_dir().join(format!("mw-metalfx-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("创建临时目录");
    Dir(dir)
}

fn cube(center: [f32; 3], size: [f32; 3], color: u32, glow: f32) -> Cube {
    Cube {
        center: center.map(f64::from),
        size,
        color,
        glow,
    }
}

fn scene_cubes() -> Vec<Cube> {
    let mut list = vec![cube([0., -1., 18.], [80., 1., 80.], 0x6fae52, 0.1)];
    for k in 0..18 {
        let (x, z) = ((k % 6) as f32 * 4.5 - 11.25, (k / 6) as f32 * 5.5 + 7.);
        let tall = 1.2 + (k * 5 % 4) as f32;
        let color = [0xd48a3b, 0x3b6cb5, 0xe0e0d8][k % 3];
        list.push(cube([x, tall * 0.5, z], [1.2, tall, 1.2], color, 0.1));
    }
    list
}

fn draw_frame(r: &mut Renderer, structures: &[Cube], t: f32, turn: f32, out: &Path) {
    let moving = [cube([-3.5 + 0.12 * t, 2.5, 5.5], [1.1; 3], 0xe9954e, 0.15)];
    let yaw = turn * t;
    let frame = Frame {
        eye: Vec3::new(0.05 * t, 3.6, -4.5).into(),
        forward: Vec3::new(yaw.sin(), -0.14, yaw.cos()).normalize(),
        up: Vec3::Y,
        seconds: 1. + t * 0.016,
        landscape: &[],
        structures,
        revision: 1,
        moving: &moving,
        fov: 60.,
        far: 200.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(out)).expect("离屏绘制");
}

fn load_rgba(path: &Path) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("打开截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("读取 PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).expect("解码 PNG");
    data
}

fn mse_psnr(a: &[u8], b: &[u8]) -> (f64, f64) {
    let sum: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| f64::from(x.abs_diff(*y)).powi(2))
        .sum();
    let mse = sum / a.len().max(1) as f64;
    let psnr = if mse <= 1e-9 {
        99.0
    } else {
        10.0 * (65025.0 / mse).log10()
    };
    (mse, psnr)
}

fn edge_energy(rgba: &[u8], w: usize, h: usize) -> f64 {
    let mut sum = 0.0f64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let (i, r, d) = ((y * w + x) * 4, (y * w + x + 1) * 4, ((y + 1) * w + x) * 4);
            for c in 0..3 {
                sum += f64::from(rgba[i + c].abs_diff(rgba[r + c]))
                    + f64::from(rgba[i + c].abs_diff(rgba[d + c]));
            }
        }
    }
    sum / ((w - 2) * (h - 2) * 3) as f64
}

fn has_visible_pixels(rgba: &[u8], min: u8) -> bool {
    rgba.chunks(4)
        .any(|p| p[0] > min || p[1] > min || p[2] > min)
}

fn general(scale: f32, sharpness: f32) -> Quality {
    Quality {
        scale,
        temporal: true,
        sharpness,
        method: UpscaleMethod::General,
    }
}

#[test]
fn gpu_report_contains_metal_and_metalfx_diagnostics() {
    let Ok(r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    if !cfg!(target_os = "macos") {
        return;
    }
    let report = r.gpu_report();
    let get = |k: &str| {
        report
            .details
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    let family = get("metal_family").expect("缺少 metal_family");
    let temporal = get("metalfx_temporal").expect("缺少 metalfx_temporal");
    let spatial = get("metalfx_spatial").expect("缺少 metalfx_spatial");
    let interp = get("metalfx_frame_interpolation").expect("缺少 metalfx_frame_interpolation");
    println!(
        "GpuReport: {} | family={family} temporal={temporal} spatial={spatial} frame_interp={interp}",
        report.name
    );
    assert!(!family.is_empty() && family != "unknown");
    for v in [temporal, spatial, interp] {
        assert!(matches!(v, "true" | "false"));
    }
}

#[test]
fn temporal_scaler_converges_supports_hdr_and_sharpening() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let mut truth = Renderer::offscreen(SIZE, false).expect("真值");
    let (dir, cubes) = (temp_dir("temporal"), scene_cubes());
    let truth_p = dir.0.join("truth.png");
    draw_frame(&mut truth, &cubes, 0., 0., &truth_p);
    let truth_img = load_rgba(&truth_p);

    r.set_quality(general(0.5, 0.0));
    let (f1_p, f12_p) = (dir.0.join("f1.png"), dir.0.join("f12.png"));
    let t0 = Instant::now();
    draw_frame(&mut r, &cubes, 0., 0., &f1_p);
    assert_eq!(r.upscale_method(), Some(UpscaleMethod::General));
    assert_eq!(r.render_size().1, None);
    for _ in 1..12 {
        draw_frame(&mut r, &cubes, 0., 0., &f12_p);
    }
    let elapsed = t0.elapsed();
    let (f1_img, f12_img) = (load_rgba(&f1_p), load_rgba(&f12_p));
    let (mse1, psnr1) = mse_psnr(&truth_img, &f1_img);
    let (mse12, psnr12) = mse_psnr(&truth_img, &f12_img);
    println!("Temporal 50% SDR (12f in {elapsed:?}): f1={mse1:.2}({psnr1:.2}dB) f12={mse12:.2}({psnr12:.2}dB)");
    assert!(psnr12 > 26.0 && mse12 <= mse1 + 2.0);

    // 锐化效果：sharpness=0.85 提升边缘对比度
    let sharp_p = dir.0.join("sharp.png");
    r.set_quality(general(0.5, 0.85));
    for _ in 0..8 {
        draw_frame(&mut r, &cubes, 0., 0., &sharp_p);
    }
    let sharp_img = load_rgba(&sharp_p);
    assert_ne!(f12_img, sharp_img);
    let e_soft = edge_energy(&f12_img, SIZE[0] as usize, SIZE[1] as usize);
    let e_sharp = edge_energy(&sharp_img, SIZE[0] as usize, SIZE[1] as usize);
    println!("MetalFX sharpen edge_energy: soft={e_soft:.3} sharp={e_sharp:.3}");
    assert!(e_sharp > e_soft);

    // 线性 HDR 路径（高档后处理 + 1x1 R16Float 曝光贴图）
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("区块");
    r.set_glow(true).expect("高档");
    r.set_quality(general(0.67, 0.3));
    let hdr_p = dir.0.join("hdr.png");
    for _ in 0..6 {
        draw_frame(&mut r, &cubes, 0., 0., &hdr_p);
    }
    assert_eq!(r.render_size().1, None);
    assert!(has_visible_pixels(&load_rgba(&hdr_p), 40));
}

#[test]
fn out_of_range_scale_falls_back_to_spatial_scaler_cleanly() {
    if !cfg!(target_os = "macos") {
        return;
    }
    // 640×400 在 0.33 比例下绘制尺寸为 211×132（>= 128），放大倍率 ~3.03x > 3.0x，自动回退空域。
    let Ok(mut r) = Renderer::offscreen([640, 400], false) else {
        return;
    };
    let (dir, cubes) = (temp_dir("spatial"), scene_cubes());
    r.set_quality(general(Quality::MIN_SCALE, 0.4));
    let out = dir.0.join("spatial.png");
    for _ in 0..4 {
        draw_frame(&mut r, &cubes, 0., 0., &out);
    }
    assert_eq!(r.upscale_method(), Some(UpscaleMethod::General));
    assert_eq!(r.render_size().1, None);
    assert!(has_visible_pixels(&load_rgba(&out), 50));
}

#[test]
fn metalfx_frame_interpolator_generates_intermediate_frame() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Ok(mut probe) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let mut supported = false;
    let res = probe.set_frame_generator(|d| {
        supported = MetalFxInterpolator::available(d);
        MetalFxInterpolator::new(d)
            .map(|i| Box::new(i) as Box<dyn FrameGenerator>)
            .unwrap_or_else(|_| Box::new(Extrapolator::new(d)))
    });
    assert!(res.is_ok());
    if !supported {
        return;
    }

    let (dir, cubes) = (temp_dir("interp"), scene_cubes());
    for scale in [1.0f32, 0.5] {
        let mut r = Renderer::offscreen(SIZE, false).expect("离屏");
        let mut truth = Renderer::offscreen(SIZE, false).expect("真值");
        r.set_quality(general(scale, 0.0));
        truth.set_quality(general(scale, 0.0));
        r.set_frame_generator(|d| Box::new(MetalFxInterpolator::new(d).expect("MetalFx")))
            .expect("插帧");
        let real_p = dir.0.join("real.png");
        let prev_p = dir.0.join("prev.png");
        let mid_p = dir.0.join("mid.png");
        let gen_p = dir.0.join("gen.png");
        for k in 0..16u32 {
            let dst = if k == 14 { &prev_p } else { &real_p };
            draw_frame(&mut r, &cubes, k as f32, 0.015, dst);
            draw_frame(&mut truth, &cubes, k as f32 - 0.5, 0.015, &mid_p);
        }
        assert_eq!(r.frame_generation_problem(), None);
        assert!(r.save_generated(&gen_p).expect("保存"));
        let (prev, curr) = (load_rgba(&prev_p), load_rgba(&real_p));
        let (mid, gen) = (load_rgba(&mid_p), load_rgba(&gen_p));
        let (mse_prev, p_prev) = mse_psnr(&mid, &prev);
        let (mse_curr, p_curr) = mse_psnr(&mid, &curr);
        let (mse_gen, p_gen) = mse_psnr(&mid, &gen);
        println!(
            "Interpolator scale={scale}: prev={mse_prev:.2}({p_prev:.2}dB) curr={mse_curr:.2}({p_curr:.2}dB) interp={mse_gen:.2}({p_gen:.2}dB)"
        );
        assert!(has_visible_pixels(&gen, 40) && mse_gen < mse_curr && mse_gen < mse_prev);

        draw_frame(&mut r, &cubes, 5000., 0.015, &real_p);
        assert!(!r.save_generated(&gen_p).expect("跳变检查"));
        for k in 5001..5004 {
            draw_frame(&mut r, &cubes, k as f32, 0.015, &real_p);
        }
        assert!(r.save_generated(&gen_p).expect("恢复检查"));
        assert_eq!(r.frame_generation_problem(), None);
    }
}
