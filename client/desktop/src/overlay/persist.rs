//! 个人路标的存取，家由领地域维护：世界目录下的 `waypoints.txt`。没有世界目录时不存。

use mw_map::Waypoints;
use mw_ui::i18n::tr_args;
use std::io::{self, Write};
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

/// 已有同名备份时换一个名字，不覆盖，也不因上次中途退出而永久写不了体征。
fn backup_legacy(dir: &Path, old: &str) -> io::Result<()> {
    let mut name = "vitals.txt.bak".to_owned();
    let mut n = 0;
    loop {
        match std::fs::File::create_new(dir.join(&name)) {
            Ok(mut file) => {
                file.write_all(old.as_bytes())?;
                return file.sync_all();
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                n += 1;
                name = format!("vitals.txt.bak.{n}");
            }
            Err(e) => return Err(e),
        }
    }
}

fn write_vitals(dir: &Path, text: &str) -> io::Result<()> {
    let path = dir.join("vitals.txt");
    match std::fs::read_to_string(&path) {
        Ok(old) if legacy_body(&old).is_some() => {
            // 仅在世界提交成功后执行。先备份，再去掉已迁移的旧首行。
            backup_legacy(dir, &old)?;
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    std::fs::write(path, text)
}

/// 新档只写 mw-vitals 文本，不再重复写重生点。
pub fn save_vitals(world: Option<&Path>, game: &mw_play::VoxelGame) -> Option<String> {
    let w = world?;
    if let Err(e) = write_vitals(w, &game.vitals_text()) {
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
    game.restore_vitals(legacy_body(&text).unwrap_or(&text));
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
