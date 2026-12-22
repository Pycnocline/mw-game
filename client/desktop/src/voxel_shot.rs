//! `--snapshot 路径`：不开窗口，等区块加载稳定后把体素局的画面存成 PNG。
//!
//! 环境变量：`MW_SEED` 种子；`MW_AT` 机位列表，形如 `x,z,偏航;x,z,偏航`（偏航为度，0 朝北；可再加一项俯仰，度），
//! `MW_DEMO=lights` 在面前放岩浆和火把，`yard` 在南边搭一座小院，`blocks` 摆出 `MW_BLOCKS` 名单，`circuit` 搭一片运行中的信号电路，比较材质用。
//! 每个机位存一张 `路径-序号.png`，玩家从高处落到那里的地面再拍；没有 `MW_AT` 时在出生点拍一张。`MW_LEAVES=0` 关掉蓬松树叶，
//! `MW_COVER=off/sparse/standard/lush` 换装饰草档位（缺省标准），
//! `MW_GLOW=1` 打开高档的光晕与自动曝光，`MW_WEATHER=rain` 或 `thunder` 换天气，
//! `MW_VIEW=12,10` 换视距和细节距离（区块，缺省只加载一小圈），
//! `MW_VISTA=目录` 载入 `mw-showcase --vista` 生成的景观存档，机位、时刻、天气和视距都按景观来，`MW_LIFT=40` 把镜头抬高这么多格，从高处看远处。

mod circuit;
mod vista;
mod yard;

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
    pitch: f32,
}

fn spots() -> Result<Vec<Spot>, String> {
    let Ok(text) = env::var("MW_AT") else {
        return Ok(Vec::new());
    };
    text.split(';')
        .map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            match v[..] {
                [x, z, yaw] => Ok(Spot {
                    x,
                    z,
                    yaw,
                    pitch: -0.05,
                }),
                [x, z, yaw, pitch] => Ok(Spot {
                    x,
                    z,
                    yaw,
                    pitch: pitch.to_radians(),
                }),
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

/// `MW_DEMO=1`：在玩家面前落下几件真实物品（方块、平面物品、一摞），看掉落物的绘制。
fn demo_drops(game: &mut VoxelGame, gpu: &mut Renderer) {
    let (feet, look) = (game.player().body.pos, game.player().look.direction());
    let fwd = Vec3::new(look.x, 0., look.z).normalize_or_zero();
    let right = Vec3::new(-fwd.z, 0., fwd.x);
    let list = [
        ("stone", 1),
        ("grass", 1),
        ("planks", 1),
        ("charcoal", 1),
        ("iron_plate", 1),
        ("sand", 40),
    ];
    for (i, (key, count)) in list.iter().enumerate() {
        let at = feet + fwd * 2.5 + right * (i as f32 - 2.5) * 0.7 + Vec3::Y * 0.5;
        game.drop_by_key(at.to_array(), key, *count);
    }
    for _ in 0..90 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    // 掉落物后面站一只被动生物，验证生物也被画出来。
    let spot = feet + fwd * 5.0;
    game.spawn_wanderer_at([spot.x, feet.y, spot.z]);
    // 低头看地面，掉落物才在画面里。
    game.player_mut().look.pitch = -0.55;
    view::set_drops(gpu, game, &game.actor_instances(1.0));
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
        "base:steam_engine_t0",
        "base:steam_engine_t1",
        "base:boiler_small_t0",
        "base:steam_tank_t0",
    ];
    for (i, name) in row.iter().enumerate() {
        if let Some(id) = game.registry().lookup(name) {
            game.set_block(BlockPos::new(x - 6 + i as i32, y, z), id);
        }
    }
}

/// `MW_DEMO=lights`：在玩家面前围出一小块岩浆，两边放火把，看灯火的颜色和范围。
fn demo_lights(game: &mut VoxelGame) {
    use mw_world::{BlockPos, BlockRegistry};
    let at = game.player().body.pos.floor().as_ivec3();
    for (name, spots) in [
        ("base:lava", &[(-1, -1, -6), (0, -1, -6), (0, -1, -7)][..]),
        ("base:torch_floor", &[(-5, 0, -5), (5, 0, -8)][..]),
    ] {
        let Some(id) = game.registry().lookup(name) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        for (x, y, z) in spots {
            game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), id);
        }
    }
}

fn capture(game: &mut VoxelGame, gpu: &mut Renderer, time: f32, path: &Path) -> Result<(), String> {
    let out = game.frame(&FrameInput::default(), 0.);
    gpu.time_of_day = time;
    if let Ok(weather) = env::var("MW_WEATHER") {
        game.set_time_hours(time * 24.);
        game.set_weather(&weather)?;
        view::WeatherView::default().update(gpu, game, out.camera.eye, 0.);
    }
    let lift = env::var("MW_LIFT").ok().and_then(|v| v.parse().ok());
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(SIZE[0] as f32, SIZE[1] as f32),
        )),
        ..Default::default()
    };
    let frame = Frame {
        eye: out.camera.eye + Vec3::Y * lift.unwrap_or(0.),
        forward: game.player().look.direction(),
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    // MW_DEMO=players 复用联机绘制入口，便于无窗口验证身体方向、头部俯仰与姓名位置。
    let mut players = Vec::new();
    if env::var("MW_DEMO").as_deref() == Ok("players") {
        let front = (frame.forward * Vec3::new(1., 0., 1.)).normalize_or_zero();
        let side = front.cross(Vec3::Y);
        for (id, dx, name) in [(1, -0.85, "Hill"), (2, 0.85, "Fern")] {
            let feet = game.player().body.pos + front * 3.6 + side * dx;
            players.push(mw_graphics::players::Avatar {
                id,
                feet,
                yaw: game.player().look.yaw + std::f32::consts::PI + dx * 0.65,
                pitch: dx * 0.18,
                swing: dx * 0.24,
                label: Some(name),
            });
        }
        gpu.set_players(&players);
    }
    let full = ctx.run_ui(raw, |ui| {
        mw_graphics::players::draw_names(ui.ctx(), &frame, &players)
    });
    gpu.draw(&frame, &ctx, full, Some(path))
}

pub fn run(
    path: &Path,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
    time_of_day: f32,
) -> Result<(), String> {
    if let Some(dir) = env::var_os("MW_VISTA") {
        return vista::run(path, Path::new(&dir), compat, tier);
    }
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.set_glow(env::var_os("MW_GLOW").is_some())?;
    // 缺省只加载一小圈，拍得快；MW_VIEW 换成游戏里的视距和细节距离。
    let view: Option<Vec<i32>> = env::var("MW_VIEW")
        .ok()
        .and_then(|v| v.split(',').map(|n| n.trim().parse().ok()).collect());
    let (radius_h, lod) = match view.as_deref() {
        Some([radius, detail]) => (*radius, mw_stream::rings_for(*radius, *detail)),
        _ => (
            9,
            vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
        ),
    };
    let cfg = StreamConfig {
        radius_h,
        radius_v: 3,
        lod,
        ..StreamConfig::default()
    };
    let seed = env::var("MW_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2026);
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, seed, cfg)?;
    if env::var("MW_LEAVES").as_deref() != Ok("0") {
        game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    }
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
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
        player.body.pos = Vec3::new(spot.x, 200., spot.z);
        player.body.vel = Vec3::ZERO;
        player.look.yaw = spot.yaw.to_radians();
        player.look.pitch = spot.pitch;
        settle(&mut game, &mut gpu);
        if env::var("MW_DEMO").as_deref() == Ok("yard") {
            yard::build(&mut game);
            settle(&mut game, &mut gpu);
        } else if env::var("MW_DEMO").as_deref() == Ok("blocks") {
            yard::gallery(&mut game);
            settle(&mut game, &mut gpu);
        } else if env::var("MW_DEMO").as_deref() == Ok("circuit") {
            circuit::build(&mut game);
            settle(&mut game, &mut gpu);
        } else if env::var("MW_DEMO").as_deref() == Ok("lights") {
            demo_lights(&mut game);
            settle(&mut game, &mut gpu);
        } else if env::var_os("MW_DEMO").is_some()
            && env::var("MW_DEMO").as_deref() != Ok("players")
        {
            demo_row(&mut game);
            settle(&mut game, &mut gpu);
            // MW_DEMO=row：只摆机器，镜头不低头看掉落物。
            if env::var("MW_DEMO").as_deref() != Ok("row") {
                demo_drops(&mut game, &mut gpu);
            }
        }
        let name = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into());
        let file: PathBuf = path.with_file_name(format!("{name}-{i}.png"));
        capture(&mut game, &mut gpu, time_of_day, &file)?;
        let stats = gpu.voxel_stats().unwrap_or_default();
        eprintln!(
            "机位 {i}：{:?} → {}，显存里 {} 个顶点、{} 个索引",
            game.player().body.pos,
            file.display(),
            stats.arena_vertices,
            stats.arena_indices,
        );
    }
    Ok(())
}
