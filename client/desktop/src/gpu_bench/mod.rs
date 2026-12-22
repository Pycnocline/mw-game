//! `--gpu-bench 目录`：离屏跑一组固定机位，导出每个画面步骤的显卡耗时。
//!
//! 世界用固定种子现生成，机位固定、游戏时间冻结，同一台机器上两次结果可直接对比。
//! `--size 2560x1440` 指定画面尺寸；`--high`、`--low` 指定光影档位，`--glow` 加上高档的光晕与自动曝光。

mod report;
mod route;

use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Renderer};
use mw_play::VoxelGame;
use mw_stream::{LodRing, StreamConfig};
use std::{ffi::OsString, path::Path};

const SEED: i64 = 42;
const RADIUS: i32 = 9;
const DEFAULT_SIZE: [u32; 2] = [1920, 1080];

fn size(args: &[OsString]) -> Result<[u32; 2], String> {
    let Some(i) = args.iter().position(|v| v == "--size") else {
        return Ok(DEFAULT_SIZE);
    };
    let text = args.get(i + 1).map(|v| v.to_string_lossy().into_owned());
    text.as_deref()
        .and_then(parse_size)
        .ok_or_else(|| "--size 的格式应为 宽x高，如 2560x1440".to_string())
}

fn parse_size(text: &str) -> Option<[u32; 2]> {
    let (w, h) = text.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0 && h > 0).then_some([w, h])
}

pub fn run(dir: &Path, args: &[OsString], compat: bool, tier: Tier) -> Result<(), String> {
    let size = size(args)?;
    let mut gpu = Renderer::offscreen(size, compat)?;
    gpu.set_glow(args.iter().any(|v| v == "--glow"))?;
    gpu.keep_offscreen_target();
    let cfg = StreamConfig {
        radius_h: RADIUS,
        radius_v: 3,
        lod: vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, SEED, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, RADIUS);
    #[cfg(feature = "lab")]
    crate::lab::apply(&mut gpu, &game);
    #[cfg(feature = "lab")]
    crate::lab::wait_far(&game);
    let results = route::run(&mut game, &mut gpu, size, dir)?;
    let info = gpu.gpu_report();
    let head = report::Head {
        adapter: info.name.clone(),
        backend: info.backend.clone(),
        driver: info.driver_info.clone(),
        size,
        tier: format!("{tier:?}"),
        build: crate::build_tag(),
    };
    report::write(dir, &head, &results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_needs_two_positive_numbers() {
        assert_eq!(parse_size("2560x1440"), Some([2560, 1440]));
        assert_eq!(parse_size("0x1440"), None);
        assert_eq!(parse_size("2560"), None);
    }
}
