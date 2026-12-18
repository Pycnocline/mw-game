//! `--voxel-snapshot 路径`：不开窗口，等区块加载稳定后把体素局的第一帧存成 PNG。

use crate::voxel_view as view;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub fn run(path: &Path, compat: bool, high: bool, time_of_day: f32) -> Result<(), String> {
    let mut gpu = Renderer::offscreen([1600, 1000], compat)?;
    let cfg = StreamConfig {
        radius_h: 9,
        radius_v: 3,
        lod: vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), high)? {
        eprintln!("{line}");
    }
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut settled = 0;
    while Instant::now() < deadline && settled < 30 {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(&mut gpu, &mut out);
        let s = game.stats();
        settled = if out.meshes.is_empty() && s.generating + s.meshing + s.lighting == 0 {
            settled + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = game.frame(&FrameInput::default(), 0.);
    gpu.time_of_day = time_of_day;
    let ctx = egui::Context::default();
    let size = egui::vec2(1600., 1000.);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let full = ctx.run(raw, |ctx| view::hud(ctx, &out.holding, "快照"));
    let frame = Frame {
        eye: out.camera.eye,
        forward: game.player().look.direction(),
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
    };
    gpu.draw(&frame, &ctx, full, Some(path))
}
