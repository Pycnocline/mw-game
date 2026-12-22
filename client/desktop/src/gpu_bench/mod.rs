//! `--gpu-bench 目录`：离屏跑一组固定机位和一条固定移动路线，导出每个绘制步骤的显卡耗时。
//!
//! 世界用固定种子现生成，机位固定、游戏时间冻结，同一台机器上两次结果可直接对比
//! （`--gpu-compare 旧.json 新.json`）。参数见 `docs/guides/gpu-bench.md`，`MW_COVER` 换装饰草档位。

mod args;
mod case;
mod compare;
mod report;
mod route;
mod scenery;
mod stations;
mod stats;
mod walk;

pub use compare::run as compare;

use crate::voxel_view as view;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_stream::{LodRing, StreamConfig};
use std::{ffi::OsString, path::Path};

const SEED: i64 = 42;

pub fn run(dir: &Path, args: &[OsString], compat: bool) -> Result<(), String> {
    let plan = args::Plan::parse(args)?;
    let first = &plan.cases[0];
    let mut gpu = Renderer::offscreen(first.size, compat)?;
    gpu.set_glow(first.glow)?;
    let cfg = StreamConfig {
        radius_h: plan.radius,
        radius_v: 3,
        lod: vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, SEED, cfg)?;
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    for line in view::enable(
        &mut gpu,
        &game.tile_blocks(),
        &game.tile_names(),
        first.tier,
    )? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, plan.radius);
    #[cfg(feature = "lab")]
    crate::lab::apply(&mut gpu, &game);
    #[cfg(feature = "lab")]
    crate::lab::wait_far(&game);
    let (series, notes) = route::run(&mut game, &mut gpu, &plan, dir)?;
    let info = gpu.gpu_report();
    let head = report::Head {
        adapter: info.name.clone(),
        backend: info.backend.clone(),
        driver: info.driver_info.clone(),
        build: crate::build_tag(),
        rounds: plan.rounds,
        radius: plan.radius,
        transient_saves_memory: info.transient_saves_memory,
        notes,
    };
    report::write(dir, &head, &series)
}
