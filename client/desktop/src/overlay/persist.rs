//! 路标与家的存取：世界目录下的 `waypoints.txt`。没有世界目录时不存。

use mw_map::Waypoints;
use std::path::{Path, PathBuf};

fn file(world: Option<&Path>) -> Option<PathBuf> {
    world.map(|w| w.join("waypoints.txt"))
}

pub fn load(world: Option<&Path>) -> Waypoints {
    file(world)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| Waypoints::from_text(&t))
        .unwrap_or_default()
}

pub fn save(world: Option<&Path>, points: &Waypoints) {
    if let Some(f) = file(world) {
        if let Err(e) = std::fs::write(&f, points.to_text()) {
            eprintln!("路标写不进 {}：{e}", f.display());
        }
    }
}

/// 已探索的地图列，存在世界目录的 `map.bin`。
pub fn load_map(world: Option<&Path>) -> mw_map::MapCache {
    world
        .and_then(|w| std::fs::read(w.join("map.bin")).ok())
        .map(|b| mw_map::MapCache::from_bytes(&b))
        .unwrap_or_default()
}

pub fn save_map(world: Option<&Path>, cache: &mw_map::MapCache) {
    if let Some(w) = world {
        if let Err(e) = std::fs::write(w.join("map.bin"), cache.to_bytes()) {
            eprintln!("地图写不进 {}：{e}", w.display());
        }
    }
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
