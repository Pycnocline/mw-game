//! 原生 Metal 集成测试共用的临时文件、PNG 读取、样例场景与像素校验辅助。
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use glam::Vec3;
use mw_metal::VoxelVertex;
use mw_scene::scene::{Cube, Frame};

pub(crate) fn temp_path(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("mw-metal-{name}-{stamp}"))
}

pub(crate) fn read_png_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(File::open(path).expect("打开 PNG 失败"));
    let mut reader = decoder.read_info().expect("读取 PNG 头失败");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("解码 PNG 失败");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

pub(crate) fn sample_cubes() -> Vec<Cube> {
    vec![
        Cube {
            center: [0.0, 0.0, -5.0],
            size: [2.4, 2.4, 2.4],
            color: 0xe84828,
            glow: 0.25,
        },
        Cube {
            center: [3.0, -0.5, -6.5],
            size: [1.8, 1.8, 1.8],
            color: 0x26c485,
            glow: 0.15,
        },
    ]
}

pub(crate) fn sample_voxel_quad(z: f32, color: [f32; 4]) -> (Vec<VoxelVertex>, Vec<u32>) {
    let (n, light) = ([0.0, 0.0, 1.0], [1.0, 0.4]);
    let verts = vec![
        VoxelVertex {
            position: [-4.0, -1.5, z],
            normal: n,
            color,
            light,
        },
        VoxelVertex {
            position: [-1.5, -1.5, z],
            normal: n,
            color,
            light,
        },
        VoxelVertex {
            position: [-1.5, 1.5, z],
            normal: n,
            color,
            light,
        },
        VoxelVertex {
            position: [-4.0, 1.5, z],
            normal: n,
            color,
            light,
        },
    ];
    (verts, vec![0, 1, 2, 0, 2, 3])
}

pub(crate) fn make_frame<'a>(eye: Vec3, seconds: f32, cubes: &'a [Cube]) -> Frame<'a> {
    Frame {
        eye: eye.into(),
        forward: Vec3::NEG_Z,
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

pub(crate) fn make_hud(size: [u32; 2], paint_banner: bool) -> (egui::Context, egui::FullOutput) {
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size[0] as f32, size[1] as f32),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(input, |ui| {
        if paint_banner {
            let p = ui.ctx().layer_painter(egui::LayerId::background());
            let panel = egui::Rect::from_min_size(egui::pos2(8.0, 8.0), egui::vec2(120.0, 44.0));
            p.rect_filled(panel, 0.0, egui::Color32::from_rgb(250, 220, 20));
            p.text(
                panel.center(),
                egui::Align2::CENTER_CENTER,
                "MW-METAL",
                egui::FontId::proportional(14.0),
                egui::Color32::BLACK,
            );
        }
    });
    (ctx, out)
}

pub(crate) fn has_visual_variance(rgba: &[u8]) -> bool {
    let (mut non_black, mut min_luma, mut max_luma) = (0usize, 255u8, 0u8);
    for px in rgba.chunks_exact(4) {
        let luma = ((px[0] as u16 + px[1] as u16 + px[2] as u16) / 3) as u8;
        if luma > 8 {
            non_black += 1;
        }
        min_luma = min_luma.min(luma);
        max_luma = max_luma.max(luma);
    }
    non_black > 500 && max_luma.saturating_sub(min_luma) > 25
}
