//! 客户端程序本体：窗口、标题界面和游戏局。
//!
//! 各平台的入口包只负责启动它。桌面入口（`main.rs`）调 [`main`]，由命令行参数选功能；
//! 手机入口自己建好窗口循环，准备好资源和存档目录后调 [`play`]。

mod agent;
mod audit;
mod bench;
mod blast_view;
mod block_icons;
#[cfg(feature = "factory")]
mod cart_cubes;
mod debug_marks;
mod diag;
mod extensions;
mod far_view;
mod frame_bench;
mod gameui;
mod global_light;
mod gpu_bench;
mod hand;
#[cfg(feature = "lab")]
mod lab;
mod metal_backend;
mod moving;
mod overlay;
pub mod particles;
mod probe;
mod sfx;
mod storage;
mod survival;
#[cfg(feature = "factory")]
mod tag_palette;
#[cfg(feature = "factory")]
mod tag_plates;
mod top_effects;
mod trace;
mod voxel_app;
#[cfg(feature = "vault")]
mod voxel_cabinet;
#[cfg(all(feature = "vault", test))]
mod voxel_craft_tests;
#[cfg(feature = "vault")]
mod voxel_drive;
mod voxel_grid;
#[cfg(feature = "vault")]
mod voxel_order;
mod voxel_pack;
#[cfg(feature = "vault")]
mod voxel_pattern;
mod voxel_shot;
mod voxel_ui;
#[cfg(feature = "vault")]
mod voxel_vault;
mod voxel_view;

use mw_graphics::voxel::pack::Tier;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::{LodRing, StreamConfig};
use mw_telemetry::Level;
use std::{env, path::Path, time::Duration};

/// 版本号与构建标记（滚动测试版由 `MW_BUILD` 注入），显示在窗口标题。
fn build_tag() -> String {
    format!(
        "{} {}",
        env!("CARGO_PKG_VERSION"),
        option_env!("MW_BUILD").unwrap_or("dev")
    )
}

/// 不需要显卡的快检：读材质包，生成一小块世界，确认能出网格并且玩家落地。
fn smoke() -> Result<(), String> {
    let (models, problems) = voxel_pack::models();
    if let Some(p) = problems.first() {
        return Err(mw_ui::i18n::tr_args(
            "desk.main.pack_problem",
            &[("problem", p)],
        ));
    }
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        lod: Vec::<LodRing>::new(),
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
    let mut meshes = 0;
    for _ in 0..3000 {
        meshes += game.frame(&FrameInput::default(), 1. / 60.).meshes.len();
        if meshes > 0 && game.player().body.on_ground {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(mw_ui::i18n::tr_args(
        "desk.main.world_timeout",
        &[("meshes", &meshes.to_string())],
    ))
}

fn run() -> Result<(), String> {
    diag::init();
    storage::apply_locale(&storage::load_settings().0.locale);
    diag::log(
        Level::Info,
        "mw_desktop",
        &format!("starting {}", build_tag()),
    );
    let args: Vec<_> = env::args_os().skip(1).collect();
    let has = |key: &str| args.iter().any(|v| v == key);
    if metal_backend::resolve_backend(&args)? == metal_backend::RenderBackend::Metal {
        return metal_backend::dispatch(&args, has("--smoke"), snapshot_time());
    }
    // 要在实验状态布防之前分流：它自己只派子进程。
    #[cfg(feature = "lab")]
    if let Some(i) = args.iter().position(|v| v == "--lab-bench") {
        return lab::bench::run(args.get(i + 1));
    }
    #[cfg(feature = "lab")]
    if lab::start(&args)? {
        return Ok(());
    }
    // 只决定开局的光影档位，不改已保存的设置。
    let tier = if has("--top") {
        Tier::Top
    } else if has("--high") {
        Tier::High
    } else if has("--low") {
        Tier::Low
    } else {
        Tier::Baseline
    };
    if has("--smoke") {
        let res = smoke();
        match &res {
            Ok(()) => diag::log(Level::Info, "mw_desktop", "smoke ok"),
            Err(e) => diag::log(Level::Error, "mw_desktop", &format!("smoke failed: {e}")),
        }
        return res;
    }
    if let Some(i) = args.iter().position(|v| v == "--gpu-bench") {
        let dir = args.get(i + 1).ok_or("--gpu-bench 需要输出目录")?;
        return gpu_bench::run(Path::new(dir), &args, has("--compat"));
    }
    if let Some(i) = args.iter().position(|v| v == "--gpu-compare") {
        let (Some(old), Some(new)) = (args.get(i + 1), args.get(i + 2)) else {
            return Err("--gpu-compare 需要旧、新两份 gpu-bench.json".into());
        };
        let again = args.get(i + 3).map(Path::new);
        return gpu_bench::compare(Path::new(old), Path::new(new), again);
    }
    if has("--bench") {
        return bench::run(&args, has("--compat"), tier);
    }
    if let Some(i) = args.iter().position(|v| v == "--frame-bench") {
        let dir = args.get(i + 1).ok_or("--frame-bench 需要输出目录")?;
        return frame_bench::run(Path::new(dir), has("--compat"), tier);
    }
    if let Some(i) = args.iter().position(|v| v == "--audit") {
        let dir = args.get(i + 1).ok_or("--audit 需要输出目录")?;
        return audit::run(Path::new(dir), has("--compat"), tier);
    }
    if let Some(i) = args.iter().position(|v| v == "--snapshot") {
        let path = args
            .get(i + 1)
            .ok_or_else(|| mw_ui::i18n::tr("desk.main.snapshot_path_missing"))?;
        return voxel_shot::run(Path::new(path), has("--compat"), tier, snapshot_time());
    }
    {
        let agent_on = agent::enabled(&args);
        agent::init(agent_on);
        probe::init(agent_on || probe::enabled(&args));
        let windows = winit::event_loop::EventLoop::new().map_err(|e| e.to_string())?;
        voxel_app::run(windows, has("--compat"), tier)
    }
}

/// 在建好的窗口循环里从标题界面开始游戏，退出时返回。画质按已保存的设置。
///
/// 调用前要让当前目录或它的上级含有 `assets/`，并让 `MW_SAVE_DIR` 或系统的
/// 数据目录变量指向可写的地方。
pub fn play(windows: winit::event_loop::EventLoop<()>) -> Result<(), String> {
    diag::init();
    storage::apply_locale(&storage::load_settings().0.locale);
    diag::log(
        Level::Info,
        "mw_desktop",
        &format!("starting {}", build_tag()),
    );
    probe::init(probe::enabled(&[]));
    voxel_app::run(windows, false, Tier::Baseline)
}

/// 截图的时刻（一天的 0..1）：`MW_TIME` 指定，默认白天。
fn snapshot_time() -> f32 {
    env::var("MW_TIME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.45)
}

/// 桌面程序的入口：按命令行参数进游戏、跑测试工具或截图。
pub fn main() -> std::process::ExitCode {
    mw_crashdump::run_helper_if_requested();
    let result = run();
    // 报错退出也算走完了退出流程；崩溃和卡死走不到这里。
    #[cfg(feature = "lab")]
    lab::exit();
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[test]
fn outage_and_collection() {
    smoke().unwrap();
}

#[test]
fn voxel_world_smoke() {
    smoke().unwrap();
}
