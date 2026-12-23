//! `MW_FLY=x,z,偏航,俯仰:高度,高度…`：新开一个世界，飞到这些高度各拍一张 `路径-高度.png`，区块以飞到的地方为中心加载。
//! 视距和游戏里一样，看得到高空时地面有没有画出来。`MW_SEED` 换种子，`MW_HOURS` 换时刻，`MW_WEATHER=rain` 换天气；
//! `MW_SIZE`、`MW_UPSCALE`、`MW_FILM` 与景观截图相同。

use super::vista::{shoot, World};
use mw_graphics::voxel::pack::Tier;
use mw_play::VistaView;
use std::path::Path;

/// 视距，水平与垂直，单位区块。
const CHUNKS: (i32, i32) = (12, 6);

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier) -> Result<(), String> {
    let wrong = || format!("MW_FLY 的格式应为 x,z,偏航,俯仰:高度,高度：{scene}");
    let numbers = |text: &str| -> Option<Vec<f32>> {
        text.split(',').map(|v| v.trim().parse().ok()).collect()
    };
    let (place, heights) = scene.split_once(':').ok_or_else(wrong)?;
    let place = numbers(place).ok_or_else(wrong)?;
    let [x, z, yaw, pitch] = place[..] else {
        return Err(wrong());
    };
    let seed = std::env::var("MW_SEED").ok().and_then(|v| v.parse().ok());
    let wet = std::env::var("MW_WEATHER").is_ok_and(|v| v == "rain");
    for height in numbers(heights).ok_or_else(wrong)? {
        let at = VistaView {
            eye: [x, height, z],
            yaw,
            pitch,
            hours: 9.,
            weather: if wet { "rain" } else { "clear" },
            dry: false,
            mood: [0., 0.5, 0.5],
            clouds: 0.,
            moon: 0.5,
            chunks: CHUNKS,
        };
        let file = super::vista::tagged(path, &format!("-{height}"));
        shoot(
            &file,
            World::New(seed.unwrap_or(2026)),
            &at,
            true,
            compat,
            tier,
        )?;
        eprintln!("高度 {height} → {}", file.display());
    }
    Ok(())
}
