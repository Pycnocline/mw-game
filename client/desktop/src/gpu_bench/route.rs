//! 固定机位路线：传到机位，等区块稳定，预热后采样。

use super::report::{Sample, Station};
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;
use std::time::{Duration, Instant};

const WARMUP: usize = 30;
const SAMPLES: usize = 120;
const SETTLE_LIMIT: Duration = Duration::from_secs(300);
/// 地下机位在出生点下方多深。
const DEPTH_BELOW: f32 = 30.;

struct Spot {
    key: &'static str,
    title: &'static str,
    /// 相对出生点的高度。
    lift: f32,
    yaw: f32,
    pitch: f32,
}

const fn spot(key: &'static str, title: &'static str, lift: f32, yaw: f32, pitch: f32) -> Spot {
    Spot {
        key,
        title,
        lift,
        yaw,
        pitch,
    }
}

const ROUTE: [Spot; 4] = [
    spot("surface_north", "地表向北远眺", 2., 0., -0.05),
    spot("surface_south", "地表向南远眺", 2., 180., -0.05),
    spot("aerial", "高空俯视", 30., 45., -0.5),
    spot(
        "underground",
        "地下小室（大量区块被挡住）",
        -DEPTH_BELOW,
        0.,
        0.,
    ),
];

fn place(game: &mut VoxelGame, at: Vec3, spot: &Spot) {
    let player = game.player_mut();
    // 连插值用的上一位置一起换掉，时间步长为零时相机才会跟过去。
    player.teleport(at);
    player.look.yaw = spot.yaw.to_radians();
    player.look.pitch = spot.pitch;
}

/// 推进到区块生成、光照、网格都空闲。游戏时间步长为零，机位和世界不动。
fn settle(game: &mut VoxelGame, gpu: &mut Renderer) -> Result<(), String> {
    let deadline = Instant::now() + SETTLE_LIMIT;
    let mut calm = 0;
    while calm < 30 {
        if Instant::now() >= deadline {
            return Err("等区块稳定超时".to_string());
        }
        let mut out = game.frame(&FrameInput::default(), 0.);
        let quiet = out.meshes.is_empty();
        #[cfg(feature = "lab")]
        crate::lab::chunks(&out, game);
        view::upload(gpu, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0;
        #[cfg(feature = "lab")]
        let busy = busy || crate::lab::busy();
        calm = if quiet && !busy { calm + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// 在脚下挖一间 5×3×5 的小室，放一支火把。
fn carve(game: &mut VoxelGame, feet: Vec3) -> Result<(), String> {
    let air = game.registry().lookup("base:air").ok_or("没有空气方块")?;
    let at = feet.floor().as_ivec3();
    for x in -2..=2 {
        for y in 0..3 {
            for z in -2..=2 {
                game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), air);
            }
        }
    }
    let torch = game
        .registry()
        .lookup("base:torch_floor")
        .ok_or("没有火把方块")?;
    game.set_block(BlockPos::new(at.x, at.y, at.z - 2), torch);
    Ok(())
}

fn draw(
    game: &mut VoxelGame,
    gpu: &mut Renderer,
    size: [u32; 2],
    seconds: f32,
    shot: Option<&Path>,
) -> Result<f32, String> {
    let mut out = game.frame(&FrameInput::default(), 0.);
    #[cfg(feature = "lab")]
    crate::lab::chunks(&out, game);
    view::upload(gpu, &mut out);
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size[0] as f32, size[1] as f32),
        )),
        ..Default::default()
    };
    let frame = Frame {
        eye: out.camera.eye,
        forward: game.player().look.direction(),
        seconds,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    let full = ctx.run_ui(raw, |_| {});
    let start = Instant::now();
    gpu.draw(&frame, &ctx, full, shot)?;
    let cpu_ms = start.elapsed().as_secs_f32() * 1000.;
    // 做完这一帧再画下一帧；时间戳在下一次 `draw` 里取回，所以读数晚一帧。
    gpu.wait_idle()?;
    Ok(cpu_ms)
}

pub(super) fn run(
    game: &mut VoxelGame,
    gpu: &mut Renderer,
    size: [u32; 2],
    dir: &Path,
) -> Result<Vec<Station>, String> {
    gpu.time_of_day = 0.45;
    std::fs::create_dir_all(dir).map_err(|e| format!("建立目录失败：{e}"))?;
    // 先在出生点落稳，再以落脚点为基准摆机位。
    settle(game, gpu)?;
    let base = game.player().body.pos;
    let mut stations = Vec::new();
    for spot in &ROUTE {
        let at = base + Vec3::Y * spot.lift;
        place(game, at, spot);
        settle(game, gpu)?;
        if spot.lift < 0. {
            carve(game, at)?;
            settle(game, gpu)?;
        }
        for i in 0..WARMUP {
            draw(game, gpu, size, i as f32 / 60., None)?;
        }
        let mut samples = Vec::with_capacity(SAMPLES);
        for i in 0..SAMPLES {
            let cpu_ms = draw(game, gpu, size, (WARMUP + i) as f32 / 60., None)?;
            samples.push(Sample {
                cpu_ms,
                gpu_ms: gpu.gpu_ms(),
                parts: gpu.gpu_parts(),
            });
        }
        let chunks = gpu.voxel_stats().unwrap_or_default();
        // 采样之后再截图，读回画面的开销不进数字。
        let shot = dir.join(format!("{}.png", spot.key));
        draw(game, gpu, size, 0., Some(&shot))?;
        eprintln!("机位 {} 完成", spot.title);
        stations.push(Station {
            key: spot.key,
            title: spot.title,
            drawn_chunks: chunks.drawn_chunks,
            draw_calls: chunks.draw_calls,
            samples,
        });
    }
    Ok(stations)
}
