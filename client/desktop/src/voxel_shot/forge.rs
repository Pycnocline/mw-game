//! `MW_FORGE=张数,间隔秒[,机位]`：在半空一键搭好熔星炉，成形后隔几秒拍一张，看斜环转没转。
//!
//! 机位 `far`（缺省）看全貌，`near` 凑近炉心。

use super::{view, SIZE};
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::megabuild::MegaNotice;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;

/// 炉底离地多高，免得和山坡重叠。
const RAISE: i32 = 12;
/// 炉心相对控制器的位置，和 `mw-structure` 的 `STAR_FORGE_CORE` 一致。
const CORE: Vec3 = Vec3::new(0.5, 111.5, -49.5);

pub fn run(
    path: &Path,
    scene: &str,
    compat: bool,
    tier: Tier,
    time_of_day: f32,
) -> Result<(), String> {
    let mut words = scene.split(',').map(str::trim);
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (shots, gap) = (number(2), number(10));
    let from = match words.next() {
        Some("near") => Vec3::new(40., 34., 62.),
        _ => Vec3::new(105., 30., 150.),
    };
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.set_glow(true)?;
    let cfg = StreamConfig {
        radius_h: 12,
        radius_v: 14,
        lod: vec![LodRing { from: 12, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 20);
    game.player_mut().body.pos = Vec3::new(304., 200., 304.);
    super::settle(&mut game, &mut gpu);
    game.set_time_hours(time_of_day * 24.);
    let feet = game.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(feet.x, feet.y + RAISE, feet.z + 40);
    let block = game.registry().lookup("base:star_forge_core_controller");
    game.set_block(at, block.ok_or("方块表里没有熔星炉控制器")?);
    step(&mut game, &mut gpu, 10);
    let cells = game.megabuild_start(at);
    let mut done = false;
    for _ in 0..200_000 {
        done = matches!(game.megabuild_tick(), Some(MegaNotice::Finished));
        step(&mut game, &mut gpu, 1);
        if done {
            break;
        }
    }
    if !done {
        return Err(format!(
            "{cells} 格里还剩 {} 格",
            game.megabuild_remaining()
        ));
    }
    super::settle(&mut game, &mut gpu);
    let core = Vec3::new(at.x as f32, at.y as f32, at.z as f32) + CORE;
    let mut moving = crate::moving::Moving::default();
    for shot in 0..shots {
        step(&mut game, &mut gpu, gap * 60);
        gpu.time_of_day = time_of_day;
        let frame = Frame {
            eye: core + from,
            forward: -from.normalize(),
            up: Vec3::Y,
            seconds: (shot * gap) as f32,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        moving.draw(&mut gpu, &mut game, &[], &frame);
        let ctx = egui::Context::default();
        let size = egui::vec2(SIZE[0] as f32, SIZE[1] as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |_| {});
        let file = format!("{}-{shot}.png", path.with_extension("").display());
        gpu.draw(&frame, &ctx, full, Some(Path::new(&file)))?;
        eprintln!("{file}：成形 {}", game.structure_plan(at).is_none());
    }
    Ok(())
}

fn step(game: &mut VoxelGame, gpu: &mut Renderer, frames: u32) {
    for _ in 0..frames {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, game, &mut out);
    }
}
