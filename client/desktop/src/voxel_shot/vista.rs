//! 光影验收景观的截图：载入 `mw-showcase --vista` 生成的存档，按景观自带的机位拍一张。
//!
//! 存档目录名就是景观标识。`MW_SIZE=宽x高` 改画面大小，默认 1920x1080。
//! `MW_UPSCALE=own:67` 用自研的时域放大、每边按 67% 绘制，`general` 是通用的，比例 100 只抗锯齿；
//! 逗号隔开几种就各拍一遍，文件名后面加上算法和比例。
//! `MW_STEPS=24` 先平移加转头走这么多帧再到机位，最后四帧各存一张（`路径-3.png` 到 `路径-0.png`），看移动时的画质；
//! 站定后再拍 `路径.png`。`MW_TURN=3` 改成每帧转 3 度。
//! `MW_FILM=200:60` 连拍 200 帧、每秒 60 帧，时间照常走，存成 `路径-000.png` 起；后面再接三项是每秒前进几格、转几度、比机位高几格。
//! `MW_GI=0` 关掉全局光照，`MW_GI=射线数:步数:缩小倍数` 换细致程度；
//! `MW_TRACE=0` 关掉体素光追，`MW_TRACE=96:2:2` 走 96 步、倒影每像素两条射线、两盏没有阴影图的灯查遮挡。
//! `MW_MIRROR=1` 或方块名在机位四周搭一个倒影对照用的小院，`MW_MIRROR=lamps` 搭一间灯很多的暗屋。
//! `MW_CARTS=3` 先让世界接着运转，等厂房里同时有这么多辆搬运车在跑（最多一分钟）。
//! `MW_FRAMEGEN=1` 走动时同时插帧：`路径-3-made.png` 是推算的画面，`路径-3-true.png` 是那一刻真正画出来的。
//! 启用 `reconstruction` 后，`MW_VISTA_PAIRS=目录` 改为导出验收序列，要求高档、光晕和至少两帧。

use super::view;
use glam::Vec3;
use mw_graphics::grid::Tracing;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_play::{Vista, VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_radiance::Detail;
use mw_scene::scene::Cube;
use mw_scene::voxel::{mood::Mood, rain::RainCover};
use mw_stream::{LodRing, StreamConfig};
use std::path::Path;
use std::time::{Duration, Instant};
pub use take::tagged;
use take::{camera, take};

mod film;
#[cfg(feature = "reconstruction")]
mod pairs;
#[cfg(feature = "reconstruction")]
pub(super) use pairs::check_dispatch;
mod take;

/// 等区块加载完的上限；视距比平常远得多。
const LOAD_LIMIT: Duration = Duration::from_secs(900);
/// 连续这么多帧没有新网格才算加载完。
const CALM: u32 = 30;
/// 一辆搬运车画成几块。
const PER_CART: usize = 5;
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

/// `MW_GI=射线数:步数:缩小倍数`，后两个可以不写；射线数 0 关掉，不设用默认。
fn global_light() -> Option<Option<Detail>> {
    let text = std::env::var("MW_GI").ok()?;
    let mut parts = text.split(':').map(|v| v.parse().ok());
    let mut next = |usual| parts.next().flatten().unwrap_or(usual);
    let usual = Detail::default();
    let detail = Detail {
        rays: next(usual.rays),
        steps: next(usual.steps),
        shrink: next(usual.shrink),
    };
    Some((detail.rays > 0).then_some(detail))
}

/// `MW_TRACE=步数:射线数:灯数`，步数 0 关掉，后两个可以不写；不设用默认。
fn tracing() -> Option<Tracing> {
    let text = std::env::var("MW_TRACE").ok()?;
    let mut parts = text.split(':').map(|part| part.parse::<u32>().ok());
    let usual = Tracing::default();
    Some(Tracing {
        steps: parts.next()??,
        rays: parts.next().flatten().unwrap_or(usual.rays),
        lamps: parts.next().flatten().unwrap_or(usual.lamps),
        ..usual
    })
}

/// `MW_UPSCALE` 里的一项：算法名加每边的百分比。
fn quality(text: &str) -> Result<Quality, String> {
    let (name, scale) = text.split_once(':').unwrap_or((text, "100"));
    let method = match name {
        "own" => UpscaleMethod::Own,
        "general" => UpscaleMethod::General,
        _ => return Err(format!("MW_UPSCALE 的算法应为 own 或 general：{name}")),
    };
    let percent: f32 = scale.parse().map_err(|_| "MW_UPSCALE 的比例要是数字")?;
    Ok(Quality {
        scale: percent / 100.,
        temporal: true,
        sharpness: 0.,
        method,
    })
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
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !out.meshes.is_empty()
            || crate::voxel_grid::busy();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
    // 挑光照时临时换个时刻看，不改机位。
    let hours = std::env::var("MW_HOURS").ok().and_then(|v| v.parse().ok());
    game.set_time_hours(hours.unwrap_or(at.hours));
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
    let world = World::Saved(world);
    shoot(path, world, &vista.view(), false, compat, tier)
}

/// 在哪个世界里拍。
#[derive(Clone, Copy)]
pub enum World<'a> {
    /// 载入这个目录里的存档。
    Saved(&'a Path),
    /// 按种子新开一个，不存盘。
    New(i64),
}

/// 在 `world` 里按机位 `at` 拍一张到 `path`；`fly` 先把玩家送到机位，区块以那里为中心加载。
pub fn shoot(
    path: &Path,
    world: World<'_>,
    at: &VistaView,
    fly: bool,
    compat: bool,
    tier: Tier,
) -> Result<(), String> {
    let size = size()?;
    let steps = std::env::var("MW_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    #[cfg(feature = "reconstruction")]
    let export = match world {
        World::Saved(dir) => pairs::request(dir, at, fly, tier, steps)?,
        World::New(_) => None,
    };
    let mut gpu = Renderer::offscreen(size, compat)?;
    if let Some(tracing) = tracing() {
        gpu.set_tracing(tracing);
    }
    if let Some(detail) = global_light() {
        crate::global_light::set(detail);
    }
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    gpu.set_depth_blur(super::depth_blur());
    let cfg = StreamConfig {
        radius_h: at.chunks.0,
        radius_v: at.chunks.1,
        lod: vec![LodRing { from: 12, step: 2 }, LodRing { from: 22, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    #[cfg(feature = "reconstruction")]
    if export.is_some() && !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    problems.iter().for_each(|p| eprintln!("{p}"));
    let (dir, seed) = match world {
        World::Saved(dir) => (Some(dir.to_path_buf()), 1),
        World::New(seed) => (None, seed),
    };
    let mut game = VoxelGame::open_with(&models, dir, seed, cfg)?;
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    // 只读：不让截图把推进过的时刻写回存档。
    game.set_manual_autosave(true);
    game.set_time_frozen(true);
    if fly {
        game.allow_flight(true);
        game.set_flying(true);
        game.teleport(Vec3::from(at.eye));
    }
    let enable = view::enable;
    #[cfg(feature = "reconstruction")]
    let enable = if export.is_some() {
        pairs::enable
    } else {
        enable
    };
    for line in enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, at.chunks.0);
    load(&mut game, &mut gpu, at)?;
    if super::mirror::build(&mut game, at)? {
        load(&mut game, &mut gpu, at)?;
    }
    // 最高档的远景在后台线程算，等它到了再拍。它按线程记着，连拍几处时先丢掉上一处的。
    crate::top_effects::reset(&mut gpu);
    crate::top_effects::ready(&mut gpu, &game);
    let eye = Vec3::from(at.eye);
    let mut weather = view::WeatherView::default();
    for _ in 0..RAIN_WARM {
        weather.update(&mut gpu, &game, eye, 0.);
    }
    if let Some((voxels, _)) = gpu.voxels() {
        // 哪一片云在头顶是机位的一部分，不随存档走过的时间变。
        let clouds = std::env::var("MW_CLOUDS").ok().and_then(|v| v.parse().ok());
        voxels.set_cloud_clock(clouds.unwrap_or(at.clouds), true);
        if let Some(sky) = voxels.sky_override.as_mut() {
            let [dust, heaps, veils] = at.mood;
            sky.mood = Mood {
                dust,
                heaps,
                veils,
                moon: at.moon,
            };
        }
    }
    view::set_submerged(&mut gpu, &game, eye);
    view::set_spectacles(&mut gpu, &game, 0.);
    if at.dry {
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.set_rain(0., &RainCover::default(), 0.);
        }
    }
    let wanted = std::env::var("MW_CARTS").ok();
    let wanted = wanted.and_then(|v| v.parse().ok()).unwrap_or(0);
    for _ in 0..3_600 {
        if carts(&game).len() >= wanted * PER_CART {
            break;
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(&mut gpu, &mut game, &mut out);
    }
    if let Some(film) = film::Film::from_env()? {
        let quality = match std::env::var("MW_UPSCALE") {
            Ok(text) => quality(&text)?,
            Err(_) => Quality::default(),
        };
        gpu.set_quality(quality);
        let parts = (&mut gpu, &mut game, &mut weather);
        return film.shoot(parts, at, size, quality.temporal, path);
    }
    let cubes = carts(&game);
    // 机器造型、掉落物和生物也定格在这一刻。
    let last = camera(at, &cubes, (0., 0.));
    crate::moving::Moving::default().draw(&mut gpu, &mut game, &[], &last);
    #[cfg(feature = "reconstruction")]
    if let Some(export) = export {
        return export.run(&mut gpu, &cubes, size);
    }
    let mut shoot = |quality: Quality, tag: &str| {
        gpu.set_quality(quality);
        take(
            &mut gpu,
            (at, &cubes),
            size,
            steps,
            quality.temporal,
            &tagged(path, tag),
        )
    };
    match std::env::var("MW_UPSCALE") {
        Ok(list) if list.contains(',') => list
            .split(',')
            .try_for_each(|t| shoot(quality(t)?, &format!("-{}", t.replace(':', "-")))),
        Ok(one) => shoot(quality(&one)?, ""),
        Err(_) => shoot(Quality::default(), ""),
    }
}

/// 厂房里正在跑的搬运车，照定格那一刻的位置画。
#[cfg(feature = "factory")]
fn carts(game: &VoxelGame) -> Vec<Cube> {
    crate::cart_cubes::cart_cubes(&game.carts())
}

#[cfg(not(feature = "factory"))]
fn carts(_: &VoxelGame) -> Vec<Cube> {
    Vec::new()
}
