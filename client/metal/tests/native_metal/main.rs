//! Apple Silicon 实机原生 Metal 与 MetalFX 集成测试。
#![cfg(target_os = "macos")]

mod helpers;

use std::path::Path;

use glam::Vec3;
use mw_metal::{compile_wgsl_to_msl, validate_wgsl_on_metal, Renderer, UpscaleMode};

use self::helpers::{
    has_visual_variance, make_frame, make_hud, read_png_rgba, sample_cubes, sample_voxel_quad,
    temp_path,
};

#[test]
fn test_1_device_probe_and_binary_archive_roundtrip() {
    let archive_path = temp_path("archive").with_extension("metallib");
    let renderer = Renderer::offscreen_with_archive([128, 128], Some(&archive_path))
        .expect("打开 Metal 后端失败");
    let report = renderer.report();
    assert!(!report.device_name.is_empty());
    assert!(report.metal_family == "Metal4" || report.metal_family == "Metal3");
    assert!(report.apple_gpu_family.starts_with("Apple"));
    assert!(report.has_unified_memory);
    assert!(report.recommended_max_working_set_bytes > 0);
    assert!(report.metalfx_temporal && report.metalfx_spatial);
    assert!(report.binary_archive_enabled);
    assert!(archive_path.exists() && std::fs::metadata(&archive_path).unwrap().len() > 0);
    drop(renderer);

    let reopened =
        Renderer::offscreen_with_archive([128, 128], Some(&archive_path)).expect("重载缓存失败");
    assert!(
        reopened.report().binary_archive_loaded,
        "二次启动应命中磁盘 MTLBinaryArchive"
    );
    let _ = std::fs::remove_file(&archive_path);
}

#[test]
fn test_2_wgsl_to_msl_and_graphics_blit_shader() {
    let blit_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../graphics/src/blit.wgsl");
    let blit_wgsl = std::fs::read_to_string(&blit_path).expect("读取 blit.wgsl 失败");
    let msl = compile_wgsl_to_msl(&blit_wgsl).expect("编译 blit.wgsl 到 MSL 失败");
    assert!(msl.source.contains("metal_stdlib"));
    assert!(msl.msl_name("vs").is_some() && msl.msl_name("fs").is_some());

    let live = validate_wgsl_on_metal(&blit_wgsl).expect("实机编译 blit.wgsl MTLLibrary 失败");
    assert_eq!(live.entry_points.len(), 2);

    let builtin_scene = include_str!("../../src/shaders/scene.wgsl");
    let live_scene = validate_wgsl_on_metal(builtin_scene).expect("实机编译 scene.wgsl 失败");
    assert!(live_scene.msl_name("vs_cube").is_some() && live_scene.msl_name("fs_sky").is_some());
}

#[test]
fn test_3_offscreen_scene_voxel_hud_snapshot() {
    let size = [320, 240];
    let mut renderer = Renderer::offscreen(size).expect("创建离屏 Metal 渲染器失败");
    renderer.set_time_of_day(0.5);
    let (verts, indices) = sample_voxel_quad(-5.5, [0.15, 0.85, 0.35, 1.0]);
    assert!(renderer.upload_chunk([0, 0, -1], 1, &verts, &indices));

    let cubes = sample_cubes();
    let frame = make_frame(Vec3::new(0.0, 0.0, 1.0), 1.0, &cubes);
    let (ctx, out) = make_hud(size, true);
    let png_path = temp_path("scene-hud").with_extension("png");
    let stats = renderer
        .draw(&frame, &ctx, out, Some(&png_path))
        .expect("离屏绘制失败");
    assert_eq!(
        (stats.cubes_drawn, stats.chunks_drawn, stats.voxel_triangles),
        (2, 1, 2)
    );
    assert!(stats.hud_primitives > 0);

    let (w, h, rgba) = read_png_rgba(&png_path);
    assert_eq!([w, h], size);
    let (mut sky, mut red, mut green, mut hud) = (0usize, 0, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let [r, g, b] = [rgba[i], rgba[i + 1], rgba[i + 2]];
            if x < 128 && y < 52 && r > 200 && g > 170 && b < 80 {
                hud += 1;
            }
            if b > r.saturating_add(25) && b > 120 {
                sky += 1;
            }
            if r > g.saturating_add(45) && r > b.saturating_add(45) {
                red += 1;
            }
            if g > r.saturating_add(30) && g > b.saturating_add(15) {
                green += 1;
            }
        }
    }
    assert!(sky > 2000, "画面中应可见蓝色天空 (实际 {sky})");
    assert!(red > 400, "画面中应可见红色立方体 (实际 {red})");
    assert!(green > 300, "画面中应可见绿色体素区块 (实际 {green})");
    assert!(hud > 500, "画面左上角应可见黄色 egui HUD (实际 {hud})");
    let _ = std::fs::remove_file(&png_path);
}

#[test]
fn test_4_single_cmdbuf_metalfx_temporal_spatial_and_interpolation() {
    let size = [320, 240];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");
    let cubes = sample_cubes();

    renderer.set_upscale(0.67, UpscaleMode::MetalFxTemporal);
    assert!(renderer.render_size()[0] < size[0]);
    let temporal_png = temp_path("metalfx-temporal").with_extension("png");
    for i in 0..4 {
        let frame = make_frame(
            Vec3::new(i as f32 * 0.08, 0.0, 1.0),
            i as f32 / 60.0,
            &cubes,
        );
        let (ctx, out) = make_hud(size, false);
        let snap = (i == 3).then_some(temporal_png.as_path());
        let stats = renderer
            .draw(&frame, &ctx, out, snap)
            .expect("Temporal 超分失败");
        assert!(stats.upscaled && stats.upscale_mode == UpscaleMode::MetalFxTemporal);
    }
    let (tw, th, trgba) = read_png_rgba(&temporal_png);
    assert_eq!([tw, th], size);
    assert!(
        has_visual_variance(&trgba),
        "Temporal 超分输出不应为纯色/黑屏"
    );
    let _ = std::fs::remove_file(&temporal_png);

    renderer.set_upscale(0.67, UpscaleMode::MetalFxSpatial);
    let spatial_png = temp_path("metalfx-spatial").with_extension("png");
    let frame = make_frame(Vec3::new(0.0, 0.0, 1.0), 0.1, &cubes);
    let (ctx, out) = make_hud(size, false);
    let stats = renderer
        .draw(&frame, &ctx, out, Some(&spatial_png))
        .expect("Spatial 超分失败");
    assert!(stats.upscaled && stats.upscale_mode == UpscaleMode::MetalFxSpatial);
    let (_, _, srgba) = read_png_rgba(&spatial_png);
    assert!(
        has_visual_variance(&srgba),
        "Spatial 超分输出不应为纯色/黑屏"
    );
    let _ = std::fs::remove_file(&spatial_png);

    if renderer.report().metalfx_frame_interpolation {
        renderer.set_upscale(1.0, UpscaleMode::Off);
        renderer
            .set_frame_interpolation(true)
            .expect("启用帧插值失败");
        for i in 0..3 {
            let frame = make_frame(
                Vec3::new(i as f32 * 0.2, 0.0, 1.0),
                (i + 1) as f32 / 60.0,
                &cubes,
            );
            let (ctx, out) = make_hud(size, false);
            let stats = renderer
                .draw(&frame, &ctx, out, None)
                .expect("插帧绘制失败");
            if i >= 1 {
                assert!(stats.frame_interpolated, "第 {i} 帧应生成 MetalFX 插帧");
            }
        }
        let (iw, ih, irgba) = renderer
            .read_interpolated_rgba()
            .expect("回读失败")
            .expect("应有插帧");
        assert_eq!([iw, ih], size);
        assert!(has_visual_variance(&irgba), "插帧输出不应为纯色/黑屏");
    }
}

#[test]
fn test_5_resize_chunk_revisions_and_wait_idle() {
    let mut renderer = Renderer::offscreen([256, 192]).expect("创建 Metal 渲染器失败");
    let (v1, i1) = sample_voxel_quad(-5.0, [0.9, 0.2, 0.2, 1.0]);
    let (v2, i2) = sample_voxel_quad(-5.0, [0.2, 0.9, 0.2, 1.0]);

    assert!(renderer.upload_chunk([1, 0, 0], 5, &v1, &i1));
    assert!(!renderer.upload_chunk([1, 0, 0], 4, &v2, &i2));
    assert!(!renderer.upload_chunk([1, 0, 0], 5, &v2, &i2));
    assert!(renderer.upload_chunk([1, 0, 0], 6, &v2, &i2));
    assert_eq!(renderer.chunk_count(), 1);

    renderer.resize([384, 216]);
    assert_eq!(renderer.size(), [384, 216]);
    let cubes = sample_cubes();
    let frame = make_frame(Vec3::new(0.0, 0.0, 1.0), 0.2, &cubes);
    let (ctx, out) = make_hud([384, 216], false);
    let stats = renderer
        .draw(&frame, &ctx, out, None)
        .expect("resize 后绘制失败");
    assert_eq!((stats.output_size, stats.chunks_drawn), ([384, 216], 1));

    assert!(renderer.remove_chunk([1, 0, 0]));
    assert!(!renderer.remove_chunk([1, 0, 0]));
    assert_eq!(renderer.chunk_count(), 0);
    renderer.wait_idle();
}
