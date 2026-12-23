//! macOS 原生 Metal 后端的样例体素场景与离屏状态叠加界面。

use glam::Vec3;
use mw_metal::{FrameStats, MetalReport, Renderer, UpscaleMode, VoxelVertex};
use mw_scene::scene::{Cube, Frame};

/// 生成用于 `--smoke`、`--snapshot` 与交互预览的代表性场景立方体。
pub(super) fn demo_cubes() -> Vec<Cube> {
    vec![
        Cube {
            center: [0.0, 1.5, 0.0],
            size: [2.0, 2.0, 2.0],
            color: 0xe65c2c,
            glow: 0.35,
        },
        Cube {
            center: [-3.4, 1.1, -1.6],
            size: [1.4, 2.2, 1.4],
            color: 0x2ca87f,
            glow: 0.15,
        },
        Cube {
            center: [3.2, 1.8, -1.2],
            size: [1.2, 3.4, 1.2],
            color: 0x3b86d1,
            glow: 0.2,
        },
        Cube {
            center: [0.0, 4.2, -3.8],
            size: [1.6, 0.9, 1.6],
            color: 0xf0c238,
            glow: 0.55,
        },
    ]
}

/// 构造一处体素平台与立柱网格并上传至原生 Metal 后端。
pub(super) fn upload_demo_voxels(renderer: &mut Renderer) {
    let (mut verts, mut indices) = (Vec::new(), Vec::new());
    push_box(
        &mut verts,
        &mut indices,
        [-6.0, -1.0, -6.0],
        [6.0, 0.0, 6.0],
        [0.34, 0.58, 0.31, 1.0],
        [0.95, 0.25],
    );
    push_box(
        &mut verts,
        &mut indices,
        [-4.0, 0.0, -4.0],
        [4.0, 0.45, 4.0],
        [0.48, 0.51, 0.54, 1.0],
        [0.9, 0.2],
    );
    push_box(
        &mut verts,
        &mut indices,
        [-4.5, 0.0, 2.2],
        [-3.2, 2.4, 3.5],
        [0.68, 0.54, 0.38, 1.0],
        [0.85, 0.3],
    );
    push_box(
        &mut verts,
        &mut indices,
        [3.0, 0.0, 2.0],
        [4.4, 1.9, 3.4],
        [0.42, 0.62, 0.72, 1.0],
        [0.85, 0.35],
    );
    renderer.upload_chunk([0, 0, 0], 1, &verts, &indices);
}

/// 组装供原生 Metal 后端绘制的 `mw_scene::scene::Frame`。
pub(super) fn demo_frame<'a>(
    eye: Vec3,
    forward: Vec3,
    seconds: f32,
    cubes: &'a [Cube],
) -> Frame<'a> {
    Frame {
        eye: eye.into(),
        forward,
        up: Vec3::Y,
        seconds,
        landscape: cubes,
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 180.0,
    }
}

/// 为离屏 `--smoke` / `--snapshot` 绘制简洁的 HUD 状态条。
pub(super) fn status_hud(
    ctx: &egui::Context,
    size: [u32; 2],
    report: &MetalReport,
    stats: FrameStats,
    mode: UpscaleMode,
    scale: f32,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size[0] as f32, size[1] as f32),
        )),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        egui::Window::new("mw-metal 预览")
            .fixed_pos(egui::pos2(16.0, 16.0))
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(format!(
                    "GPU: {} ({} / {})",
                    report.device_name, report.metal_family, report.apple_gpu_family
                ));
                ui.label(format!(
                    "MetalFX: {:?} | 渲染比例: {:.0}%",
                    mode,
                    scale * 100.0
                ));
                if stats.output_size[0] > 0 {
                    ui.label(format!(
                        "分辨率: {}x{} -> {}x{} | 超分={}",
                        stats.render_size[0],
                        stats.render_size[1],
                        stats.output_size[0],
                        stats.output_size[1],
                        stats.upscaled
                    ));
                }
            });
    })
}

fn push_box(
    verts: &mut Vec<VoxelVertex>,
    idx: &mut Vec<u32>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
    light: [f32; 2],
) {
    let faces = [
        (
            [0.0, 1.0, 0.0],
            [
                [min[0], max[1], max[2]],
                [max[0], max[1], max[2]],
                [max[0], max[1], min[2]],
                [min[0], max[1], min[2]],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [min[0], min[1], min[2]],
                [max[0], min[1], min[2]],
                [max[0], min[1], max[2]],
                [min[0], min[1], max[2]],
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                [min[0], min[1], max[2]],
                [max[0], min[1], max[2]],
                [max[0], max[1], max[2]],
                [min[0], max[1], max[2]],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [max[0], min[1], min[2]],
                [min[0], min[1], min[2]],
                [min[0], max[1], min[2]],
                [max[0], max[1], min[2]],
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                [max[0], min[1], max[2]],
                [max[0], min[1], min[2]],
                [max[0], max[1], min[2]],
                [max[0], max[1], max[2]],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [min[0], min[1], min[2]],
                [min[0], min[1], max[2]],
                [min[0], max[1], max[2]],
                [min[0], max[1], min[2]],
            ],
        ),
    ];
    for (normal, corners) in faces {
        let base = verts.len() as u32;
        for position in corners {
            verts.push(VoxelVertex {
                position,
                normal,
                color,
                light,
            });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}
