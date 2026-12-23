//! `--snapshot 路径`：不开窗口，等区块加载稳定后把体素局的画面存成 PNG。
//!
//! 环境变量：`MW_SEED` 种子；`MW_AT` 机位列表，形如 `x,z,偏航;x,z,偏航`（偏航为度，0 朝北；可再加一项俯仰，度），
//! `MW_DEMO=lights` 在面前放岩浆和火把，`yard` 在南边搭一座小院，`blocks` 摆出 `MW_BLOCKS` 名单，`surfaces` 摆材质样板，`ice` 搭冰池，`glass` 搭玻璃样板，`circuit` 搭一片运行中的信号电路，`halls` 见 `halls`，`stream` 引一股水流下几级台阶，`bend` 是会转弯分叉的平渠，`tank` 是两面玻璃的水池；`MW_SECONDS=2.5` 指定动画走到第几秒，看水波、流水和草叶怎么动。
//! 每个机位存一张 `路径-序号.png`，玩家从高处落到那里的地面再拍；没有 `MW_AT` 时在出生点拍一张。`MW_LEAVES=0` 关掉蓬松树叶，
//! `MW_COVER=off/sparse/standard/lush` 换装饰草档位（缺省标准），`MW_GLOW=1` 打开高档的光晕与自动曝光，`MW_WEATHER=rain` 或 `thunder` 换天气，`MW_VIEW=12,10` 换视距和细节距离（区块，缺省只加载一小圈），
//! `MW_VISTA=目录` 载入 `mw-showcase --vista` 生成的景观存档，机位、时刻、天气和视距都按景观来，
//! 再用 `MW_TILT=-20` 可以把镜头压低这么多度，看俯视时的倒影；
//! `MW_LIFT=40` 把镜头抬高这么多格，从高处看远处；`MW_RIGS=场景.json` 改拍机器造型，见 `rigs`。
//! `MW_RING=6` 放一座大环，跑上去六秒连拍，见 `ring`；`MW_FORGE=8,30` 搭一座熔星炉再从楼梯塔走上环，写 `behind` 则拍第三人称，见 `forge`。
//! `MW_CAMPUS=目录` 载入 `mw-showcase --vista campus-…` 生成的厂区存档，按自带机位各拍一张，见 `campus`。
//! `MW_CLIMB=150,300,600` 让玩家飞到这么高往下看，见 `climb`。
//! `MW_HAND=torch` 画出拿着东西的手，`MW_HAND_FILM=目录` 录手的短片，见 `hand`。
//! `MW_VEHICLES=car,3` 搭一辆现成的载具开出去，从旁边跟拍三秒，见 `vehicles`；`MW_FLY` 飞到几个高度各拍一张，见 `fly`；
//! `MW_TRIAL` 在功能试玩场景里拍，见 `trial`。

#[cfg(feature = "factory")]
mod afar;
mod campus;
mod circuit;
mod climb;
#[cfg(feature = "reconstruction")]
mod dataset;
mod demos;
mod figures;
mod fly;
#[cfg(feature = "factory")]
mod forge;
#[cfg(feature = "factory")]
mod halls;
mod hand;
mod machines;
mod mirror;
mod rigs;
mod ring;
mod rooms;
mod spots;
#[cfg(feature = "trials")]
mod trial;
mod vehicles;
mod vista;
mod yard;

use crate::voxel_view as view;
use demos::{demo_bend, demo_drops, demo_lights, demo_row, demo_stream, demo_tank};
use glam::Vec3;
use mw_graphics::{DepthBlur, Renderer};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use spots::spots;
use std::{
    env,
    path::Path,
    time::{Duration, Instant},
};

const SIZE: [u32; 2] = [1600, 1000];

/// 推进到流水线空闲并且玩家站稳。
fn settle(game: &mut VoxelGame, gpu: &mut Renderer) {
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut calm = 0;
    while Instant::now() < deadline && calm < 30 {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !game.player().body.on_ground
            || crate::voxel_grid::busy();
        calm = if out.meshes.is_empty() && !busy {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// MW_BLUR=play 是游戏里只虚背景的景深，其他值是前后都虚的拍照景深，不写就不虚。
fn depth_blur() -> DepthBlur {
    match env::var("MW_BLUR").as_deref() {
        Ok("play") => DepthBlur::Background,
        Ok(_) => DepthBlur::Photo,
        Err(_) => DepthBlur::Off,
    }
}

fn capture(game: &mut VoxelGame, gpu: &mut Renderer, time: f32, path: &Path) -> Result<(), String> {
    let out = game.frame(&FrameInput::default(), 0.);
    gpu.time_of_day = time;
    if let Ok(weather) = env::var("MW_WEATHER") {
        game.set_time_hours(time * 24.);
        game.set_weather(&weather)?;
        view::WeatherView::default().update(gpu, game, out.camera.eye.as_vec3(), 0.);
    }
    crate::top_effects::ready(gpu, game);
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
        eye: out.camera.eye + glam::DVec3::Y * lift.unwrap_or(0.),
        forward: game.player().look.direction(),
        up: Vec3::Y,
        seconds: env::var("MW_SECONDS").map_or(0., |s| s.parse().unwrap_or(0.)),
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    view::set_submerged(gpu, game, frame.eye.as_vec3());
    // MW_DEMO=players 复用联机绘制入口，便于无窗口验证身体方向、头部俯仰与姓名位置。
    let (mut moving, mut names) = (crate::moving::Moving::default(), Vec::new());
    if env::var("MW_DEMO").as_deref() == Ok("players") {
        (moving.people.seen, names) = figures::pair(game, frame.forward);
    }
    moving.people.unseen = Some(game.own_person(false));
    moving.draw(gpu, game, &out.actors, &frame);
    if env::var("MW_DEMO").as_deref() == Ok("figures") {
        figures::lineup(gpu, game);
    }
    let full = ctx.run_ui(raw, |ui| {
        mw_graphics::players::draw_names(ui.ctx(), &frame, &names)
    });
    if let Some(dir) = env::var_os("MW_HAND_FILM") {
        return hand::film(gpu, game, &frame, Path::new(&dir), |gpu, file| {
            let empty = ctx.run_ui(Default::default(), |_| {});
            gpu.draw(&frame, &ctx, empty, Some(file))
        });
    }
    hand::still(gpu, game, &frame)?;
    gpu.draw(&frame, &ctx, full, Some(path))
}

pub fn run(
    path: &Path,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
    time_of_day: f32,
) -> Result<(), String> {
    #[cfg(feature = "reconstruction")]
    vista::check_dispatch(env::var_os)?;
    let hours = env::var("MW_HOURS")
        .ok()
        .and_then(|v| v.parse::<f32>().ok());
    let time_of_day = hours.map_or(time_of_day, |h| h / 24.);
    #[cfg(feature = "reconstruction")]
    if let Some(out) = env::var_os("MW_DATASET") {
        return dataset::run(Path::new(&out), tier);
    }
    if let Some(scene) = env::var_os("MW_RIGS") {
        return rigs::run(path, Path::new(&scene), compat, tier);
    }
    let text = |name| env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    if let Some(scene) = text("MW_VEHICLES") {
        return vehicles::run(path, &scene, compat, tier);
    }
    if let Some(scene) = env::var_os("MW_RING") {
        return ring::run(path, &scene.to_string_lossy(), compat, tier, time_of_day);
    }
    #[cfg(feature = "factory")]
    if let Some(scene) = env::var_os("MW_FORGE") {
        return forge::run(path, &scene.to_string_lossy(), compat, tier, time_of_day);
    }
    if let Some(heights) = env::var_os("MW_CLIMB") {
        return climb::run(path, &heights.to_string_lossy(), compat, tier, time_of_day);
    }
    if let Some(dir) = env::var_os("MW_VISTA") {
        return vista::run(path, Path::new(&dir), compat, tier);
    }
    if let Some(scene) = text("MW_FLY") {
        return fly::run(path, &scene, compat, tier);
    }
    #[cfg(feature = "trials")]
    if let Some(scene) = text("MW_TRIAL") {
        return trial::run(path, &scene, compat, tier);
    }
    if let Some(dir) = env::var_os("MW_CAMPUS") {
        return campus::run(path, Path::new(&dir), compat, tier);
    }
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.set_glow(env::var_os("MW_GLOW").is_some())?;
    gpu.set_depth_blur(depth_blur());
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
        player.body.pos = Vec3::new(spot.x, spot.y, spot.z).as_dvec3();
        player.body.vel = Vec3::ZERO;
        player.look.yaw = spot.yaw.to_radians();
        player.look.pitch = spot.pitch;
        settle(&mut game, &mut gpu);
        let demo = env::var("MW_DEMO").ok();
        match demo.as_deref() {
            None | Some("players") => {}
            Some(kind) => {
                match kind {
                    "yard" => yard::build(&mut game),
                    "figures" => figures::stage(&mut game),
                    "blocks" => yard::gallery(&mut game),
                    "glass" => yard::glass(&mut game),
                    "glass_seams" => yard::glass_seams(&mut game),
                    "ice" => yard::ice(&mut game),
                    "ice_lake" => yard::ice_lake(&mut game),
                    "surfaces" => yard::surfaces(&mut game),
                    "machines" => machines::build(&mut game),
                    "plate_line" => machines::plate_line(&mut game),
                    "steelworks" => machines::steelworks(&mut game),
                    "early" => machines::early(&mut game),
                    "assembly" => machines::assembly(&mut game),
                    #[cfg(feature = "factory")]
                    "halls" => halls::build(&mut game),
                    "circuit" => circuit::build(&mut game),
                    "lights" => demo_lights(&mut game),
                    "stream" => demo_stream(&mut game, &mut gpu),
                    "bend" => demo_bend(&mut game, &mut gpu),
                    "tank" => demo_tank(&mut game, &mut gpu),
                    _ => demo_row(&mut game),
                }
                settle(&mut game, &mut gpu);
                // MW_DEMO=row：只摆机器，镜头不低头看掉落物。
                if matches!(kind, "1" | "drops") {
                    demo_drops(&mut game);
                }
            }
        }
        let file = vista::tagged(path, &format!("-{i}"));
        capture(&mut game, &mut gpu, time_of_day, &file)?;
        let stats = gpu.voxel_stats().unwrap_or_default();
        eprintln!(
            "机位 {i}：{:?} → {}，显存里 {} 个顶点",
            game.player().body.pos,
            file.display(),
            stats.arena_vertices,
        );
    }
    Ok(())
}
