//! `MW_TRIAL=场景标识:x,y,z,偏航,俯仰,时刻`：现搭一个“功能试玩”场景，站在给定的眼睛位置拍一张。
//! 偏航 0 朝北、向右为正，俯仰向上为正，单位度。用来照着玩家的截图复现问题；
//! `MW_BLUR`、`MW_SIZE`、`MW_UPSCALE`、`MW_STEPS` 与景观截图相同。

use super::vista::{shoot, World};
use mw_graphics::voxel::pack::Tier;
use mw_play::VistaView;
use std::path::Path;

/// 视距，水平与垂直，单位区块。
const CHUNKS: (i32, i32) = (8, 3);

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier) -> Result<(), String> {
    let wrong = || format!("MW_TRIAL 的格式应为 标识:x,y,z,偏航,俯仰,时刻：{scene}");
    let (id, place) = scene.split_once(':').ok_or_else(wrong)?;
    let place: Option<Vec<f32>> = place.split(',').map(|v| v.trim().parse().ok()).collect();
    let Some([x, y, z, yaw, pitch, hours]) = place.as_deref() else {
        return Err(wrong());
    };
    let dir = std::env::temp_dir().join(format!("mw-trial-shot-{}", std::process::id()));
    mw_trials::build(id, &dir)?;
    let at = VistaView {
        eye: [*x, *y, *z],
        yaw: *yaw,
        pitch: *pitch,
        hours: *hours,
        weather: "clear",
        dry: false,
        mood: [0., 0.5, 0.5],
        clouds: 0.,
        moon: 0.5,
        chunks: CHUNKS,
    };
    let shot = shoot(path, World::Saved(&dir), &at, false, compat, tier);
    let _ = std::fs::remove_dir_all(&dir);
    shot
}
