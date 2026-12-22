//! 光影验收景观的截图：载入 `mw-showcase --vista` 生成的存档，按景观自带的机位拍一张。
//!
//! 存档目录名就是景观标识。`MW_SIZE=宽x高` 改画面大小，默认 1920x1080。

use super::view;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::{Vista, VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_scene::voxel::rain::RainCover;
use mw_stream::{LodRing, StreamConfig};
use std::path::Path;
use std::time::{Duration, Instant};

/// 等区块加载完的上限；视距比平常远得多。
const LOAD_LIMIT: Duration = Duration::from_secs(900);
/// 连续这么多帧没有新网格才算加载完。
const CALM: u32 = 30;
/// 能不能淋到雨每帧只算几行，拍之前先把一圈都算完。
const RAIN_WARM: usize = 8;

fn size() -> Result<[u32; 2], String> {
    let Ok(text) = std::env::var("MW_SIZE") else {
        return Ok([1920, 1080]);
    };
    text.split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or_else(|| format!("MW_SIZE 的格式应为 宽x高：{text}"))
}

/// 定住玩家和时刻，直到视距内的区块都画得出来。
fn load(game: &mut VoxelGame, gpu: &mut Renderer, at: &VistaView) -> Result<(), String> {
    let deadline = Instant::now() + LOAD_LIMIT;
    let mut calm = 0;
    while calm < CALM {
        if Instant::now() > deadline {
            return Err("景观迟迟没有加载完".into());
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0 || !out.meshes.is_empty();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
    game.set_time_hours(at.hours);
    game.set_weather(at.weather).map(drop)
}

pub fn run(path: &Path, world: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let slug = world.file_name().unwrap_or_default().to_string_lossy();
    let vista = Vista::ALL
        .into_iter()
        .find(|v| v.slug() == slug)
        .ok_or_else(|| format!("{} 不是景观存档", world.display()))?;
    if !world.is_dir() {
        return Err(format!("没有存档目录 {}", world.display()));
    }
    let at = vista.view();
    let size = size()?;
    let mut gpu = Renderer::offscreen(size, compat)?;
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    let cfg = StreamConfig {
        radius_h: at.chunks.0,
        radius_v: at.chunks.1,
        lod: vec![LodRing { from: 12, step: 2 }, LodRing { from: 22, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, Some(world.to_path_buf()), 1, cfg)?;
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    // 只读：不让截图把推进过的时刻写回存档。
    game.set_manual_autosave(true);
    game.set_time_frozen(true);
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, at.chunks.0);
    load(&mut game, &mut gpu, &at)?;
    let look = &mut game.player_mut().look;
    look.yaw = at.yaw.to_radians();
    look.pitch = at.pitch.to_radians();
    let eye = Vec3::from(at.eye);
    let mut weather = view::WeatherView::default();
    for _ in 0..RAIN_WARM {
        weather.update(&mut gpu, &game, eye, 0.);
    }
    if at.dry {
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.set_rain(0., &RainCover::default());
        }
    }
    let ctx = egui::Context::default();
    let points = egui::vec2(size[0] as f32, size[1] as f32);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    let frame = Frame {
        eye,
        forward: game.player().look.direction(),
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        // 远裁剪面放到视距四角之外，远山才画得出来。
        far: at.chunks.0 as f32 * 16. * 1.5,
    };
    let full = ctx.run_ui(raw, |_| {});
    gpu.draw(&frame, &ctx, full, Some(path))
}
