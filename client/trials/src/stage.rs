//! 按场景表现搭一份存档。

use crate::{find, Scene};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_PRESET;
use std::path::Path;

/// 在 `dir` 里现搭场景 `id` 的存档；目录里原有的内容会被删掉，所以只能给试玩专用目录。
pub fn build(id: &str, dir: &Path) -> Result<(), String> {
    let trial = find(id).ok_or_else(|| format!("没有试玩场景 {id}"))?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let setup = match trial.scene {
        Scene::Vista(vista) => return mw_showcase::vista::build(vista, dir),
        Scene::Flat(setup) | Scene::Sweep(setup) => setup,
    };
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )?;
    game.set_background_save()?;
    mw_showcase::ctx::hover(&mut game);
    setup(&mut game)?;
    game.set_time_hours(10.);
    game.save()
}
