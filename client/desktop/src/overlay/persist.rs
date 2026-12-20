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

/// 旧档首行的个人重生点由 mw-play 开档时处理，桌面端只还原后面的体征。
fn legacy_body(text: &str) -> Option<&str> {
    let (head, rest) = text.split_once('\n').unwrap_or((text, ""));
    (head.split_whitespace().next() == Some("respawn")).then_some(rest)
}

/// 从开档读到的玩家记录还原体征和饮食。记录由宿主随世界同代保存，不再读写旧侧车文件。
pub fn load_vitals(game: &mut mw_play::VoxelGame) {
    let record = game.player_record().record.clone();
    if let Some(text) = &record.vitals {
        game.restore_vitals(legacy_body(text).unwrap_or(text));
    }
    if let Some(text) = &record.diet {
        game.restore_hunger(text);
    }
}
