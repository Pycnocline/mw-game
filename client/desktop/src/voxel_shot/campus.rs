//! 样板厂区的截图：载入 `mw-showcase --vista campus-…` 生成的存档，按存档里 `campus-views.txt` 的机位逐张拍。
//!
//! 每行一个机位：名称、眼睛坐标（y 从地面算起）、偏航、俯仰（度）、时刻（小时）。
//! `MW_VIEW=17,8` 换水平与垂直视距（区块）。

use super::vista::{shoot, World};
use mw_graphics::voxel::pack::Tier;
use mw_play::VistaView;
use std::path::Path;

/// 超平坦预设的地面高度。
const GROUND: f32 = 64.;

pub fn run(path: &Path, world: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let list = std::fs::read_to_string(world.join("campus-views.txt"))
        .map_err(|e| format!("读不到机位：{e}"))?;
    let only = std::env::var("MW_ONLY").ok();
    let reach: Vec<i32> = std::env::var("MW_VIEW")
        .unwrap_or_default()
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    let chunks = match reach[..] {
        [h, v] => (h, v),
        _ => (17, 7),
    };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    for line in list.lines() {
        let mut parts = line.split(' ');
        let name = parts.next().unwrap_or_default();
        let n: Vec<f32> = parts.filter_map(|v| v.parse().ok()).collect();
        let [x, y, z, yaw, pitch, hours] = n[..] else {
            return Err(format!("看不懂的机位：{line}"));
        };
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let at = VistaView {
            eye: [x + 0.5, y + GROUND + 0.5, z + 0.5],
            yaw,
            pitch,
            hours,
            weather: "clear",
            dry: false,
            mood: [0., 0.5, 0.5],
            clouds: 0.,
            moon: 0.5,
            chunks,
        };
        let file = path.with_file_name(format!("{stem}-{name}.png"));
        shoot(&file, World::Saved(world), &at, true, compat, tier)?;
        eprintln!("机位 {name} → {}", file.display());
    }
    Ok(())
}
