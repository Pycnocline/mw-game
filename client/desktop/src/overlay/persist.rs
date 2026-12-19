//! 个人路标的存取，家由领地域维护：世界目录下的 `waypoints.txt`。没有世界目录时不存。

use mw_map::Waypoints;
use mw_ui::i18n::tr_args;
use std::path::{Path, PathBuf};

fn file(world: Option<&Path>) -> Option<PathBuf> {
    world.map(|w| w.join("waypoints.txt"))
}

pub fn save(world: Option<&Path>, points: &Waypoints) -> Option<String> {
    let f = file(world)?;
    #[cfg_attr(not(feature = "claims"), allow(unused_mut))]
    let mut points = points.clone();
    #[cfg(feature = "claims")]
    {
        points.home = None;
    }
    if let Err(e) = std::fs::write(&f, points.to_text()) {
        let msg = tr_args(
            "desk.persist.waypoints_write",
            &[("path", &f.display().to_string()), ("err", &e.to_string())],
        );
        eprintln!("{msg}");
        return Some(msg);
    }
    None
}

/// 已探索的地图列，存在世界目录的 `map.bin`。
pub fn load_map(world: Option<&Path>) -> mw_map::MapCache {
    world
        .and_then(|w| std::fs::read(w.join("map.bin")).ok())
        .map(|b| mw_map::MapCache::from_bytes(&b))
        .unwrap_or_default()
}

pub fn save_map(world: Option<&Path>, cache: &mw_map::MapCache) -> Option<String> {
    let w = world?;
    if let Err(e) = std::fs::write(w.join("map.bin"), cache.to_bytes()) {
        let msg = tr_args(
            "desk.persist.map_write",
            &[("path", &w.display().to_string()), ("err", &e.to_string())],
        );
        eprintln!("{msg}");
        return Some(msg);
    }
    None
}

/// 作弊开关，存在世界目录的 `cheats.txt`。
pub fn load_cheats(world: Option<&Path>) -> bool {
    world
        .and_then(|w| std::fs::read_to_string(w.join("cheats.txt")).ok())
        .is_some_and(|t| t.trim() == "on")
}

pub fn save_cheats(world: Option<&Path>, on: bool) {
    if let Some(w) = world {
        let _ = std::fs::write(w.join("cheats.txt"), if on { "on" } else { "off" });
    }
}

/// 生命状态与重生点，存在世界目录的 `vitals.txt`：第一行 `respawn x y z`（或 `respawn none`），
/// 其余是 `mw-vitals` 的文本。
pub fn save_vitals(world: Option<&Path>, game: &mw_play::VoxelGame) -> Option<String> {
    let w = world?;
    let line = match game.respawn_override() {
        Some(p) => format!("respawn {} {} {}", p.x, p.y, p.z),
        None => "respawn none".to_string(),
    };
    let text = format!("{line}\n{}", game.vitals_text());
    if let Err(e) = std::fs::write(w.join("vitals.txt"), text) {
        let msg = tr_args(
            "desk.persist.vitals_write",
            &[("path", &w.display().to_string()), ("err", &e.to_string())],
        );
        eprintln!("{msg}");
        return Some(msg);
    }
    None
}

pub fn load_vitals(world: Option<&Path>, game: &mut mw_play::VoxelGame) {
    let Some(text) = world.and_then(|w| std::fs::read_to_string(w.join("vitals.txt")).ok()) else {
        return;
    };
    let (head, rest) = text.split_once('\n').unwrap_or((&text, ""));
    let v: Vec<f32> = head
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.parse().ok())
        .collect();
    if let [x, y, z] = v[..] {
        game.set_respawn(Some(glam::Vec3::new(x, y, z)));
    }
    game.restore_vitals(rest);
}

/// 饮食强度与饱腹，存在世界目录的 `diet.txt`。
pub fn save_diet(world: Option<&Path>, game: &mw_play::VoxelGame) -> Option<String> {
    let w = world?;
    if let Err(e) = std::fs::write(w.join("diet.txt"), game.hunger_text()) {
        let msg = tr_args(
            "desk.persist.diet_write",
            &[("path", &w.display().to_string()), ("err", &e.to_string())],
        );
        eprintln!("{msg}");
        return Some(msg);
    }
    None
}

pub fn load_diet(world: Option<&Path>, game: &mut mw_play::VoxelGame) {
    if let Some(t) = world.and_then(|w| std::fs::read_to_string(w.join("diet.txt")).ok()) {
        game.restore_hunger(&t);
    }
}
