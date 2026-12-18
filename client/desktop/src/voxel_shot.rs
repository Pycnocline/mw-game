//! `--voxel-snapshot 路径`：不开窗口，等区块加载稳定后把体素局的画面存成 PNG。
//!
//! 环境变量：`MW_SEED` 种子；`MW_AT` 机位列表，形如 `x,z,偏航;x,z,偏航`（偏航为度，0 朝北），
//! 每个机位存一张 `路径-序号.png`，玩家从高处落到那里的地面再拍；没有 `MW_AT` 时在出生点拍一张。

use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use std::{
    env,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SIZE: [u32; 2] = [1600, 1000];

struct Spot {
    x: f32,
    z: f32,
    yaw: f32,
}

fn spots() -> Result<Vec<Spot>, String> {
    let Ok(text) = env::var("MW_AT") else {
        return Ok(Vec::new());
    };
    text.split(';')
        .map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            match v[..] {
                [x, z, yaw] => Ok(Spot { x, z, yaw }),
                _ => Err(format!("MW_AT 的机位格式应为 x,z,偏航：{s}")),
            }
        })
        .collect()
}

/// 推进到流水线空闲并且玩家站稳。
fn settle(game: &mut VoxelGame, gpu: &mut Renderer) {
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut calm = 0;
    while Instant::now() < deadline && calm < 30 {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0 || !game.player().body.on_ground;
        calm = if out.meshes.is_empty() && !busy {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `MW_DEMO=1`：在玩家面前摆几件掉落物（方块、平面物品、一摞），看掉落物的绘制。
fn demo_drops(game: &VoxelGame, gpu: &mut Renderer) {
    use mw_scene::voxel::drops::{bob, copies_for, drop_meshes, spin, DropInstance, DropShape};
    let tiles = game.tile_blocks();
    let find = |part: &str| tiles.iter().find(|(n, _)| n.contains(part)).map(|t| t.1);
    let (feet, look) = (game.player().body.pos, game.player().look.direction());
    let fwd = Vec3::new(look.x, 0., look.z).normalize_or_zero();
    let right = Vec3::new(-fwd.z, 0., fwd.x);
    let mut drops = Vec::new();
    for (i, part) in ["stone", "grass", "planks", "sand", "log"]
        .iter()
        .enumerate()
    {
        let Some(t) = find(part) else { continue };
        let at = feet + fwd * 2.5 + right * (i as f32 - 2.) * 0.7;
        let age = i as f32 * 0.9;
        let shape = if i == 3 {
            DropShape::Sprite { tile: t[2] }
        } else {
            DropShape::Cube { tiles: t }
        };
        drops.push(DropInstance {
            pos: at.to_array(),
            yaw: spin(age),
            lift: bob(age),
            shape,
            copies: copies_for(if i == 4 { 40 } else { 1 }),
            block_light: 0,
            sky_light: 255,
        });
    }
    if let Some((voxels, device)) = gpu.voxels() {
        voxels.set_dynamic(device, &drop_meshes(&drops, 1));
    }
}

/// `MW_DEMO=1`：在玩家面前的地上摆一排机器和线缆，看三维模型。
fn demo_row(game: &mut VoxelGame) {
    use mw_world::{BlockPos, BlockRegistry};
    let feet = game.player().body.pos;
    let (x, y, z) = (
        feet.x.floor() as i32,
        feet.y.floor() as i32,
        feet.z.floor() as i32 - 4,
    );
    let row = [
        "base:generator",
        "base:cable_t1",
        "base:cable_t3",
        "base:cable_t5",
        "base:press",
        "base:pipe_t2",
        "base:assembler",
    ];
    for (i, name) in row.iter().enumerate() {
        if let Some(id) = game.registry().lookup(name) {
            game.set_block(BlockPos::new(x - 3 + i as i32, y, z), id);
        }
    }
}

fn capture(game: &mut VoxelGame, gpu: &mut Renderer, time: f32, path: &Path) -> Result<(), String> {
    let out = game.frame(&FrameInput::default(), 0.);
    gpu.time_of_day = time;
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(SIZE[0] as f32, SIZE[1] as f32),
        )),
        ..Default::default()
    };
    let full = ctx.run(raw, |_| {});
    let frame = Frame {
        eye: out.camera.eye,
        forward: game.player().look.direction(),
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    gpu.draw(&frame, &ctx, full, Some(path))
}

pub fn run(path: &Path, compat: bool, high: bool, time_of_day: f32) -> Result<(), String> {
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    let radius_h = 9;
    let cfg = StreamConfig {
        radius_h,
        radius_v: 3,
        lod: vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
        ..StreamConfig::default()
    };
    let seed = env::var("MW_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2026);
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, seed, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), high)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, radius_h);
    let spots = spots()?;
    if spots.is_empty() {
        settle(&mut game, &mut gpu);
        return capture(&mut game, &mut gpu, time_of_day, path);
    }
    for (i, spot) in spots.iter().enumerate() {
        let player = game.player_mut();
        player.body.pos = Vec3::new(spot.x, 110., spot.z);
        player.body.vel = Vec3::ZERO;
        player.look.yaw = spot.yaw.to_radians();
        player.look.pitch = -0.05;
        settle(&mut game, &mut gpu);
        if env::var_os("MW_DEMO").is_some() {
            demo_row(&mut game);
            settle(&mut game, &mut gpu);
            demo_drops(&game, &mut gpu);
        }
        let name = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into());
        let file: PathBuf = path.with_file_name(format!("{name}-{i}.png"));
        capture(&mut game, &mut gpu, time_of_day, &file)?;
        eprintln!(
            "机位 {i}：{:?} → {}",
            game.player().body.pos,
            file.display()
        );
    }
    Ok(())
}
