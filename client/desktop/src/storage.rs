mod roots;
mod worlds;

pub use worlds::{
    continue_candidates, copy_world_slug, format_skipped_notice, selected_world_dir,
    unique_backup_stamp, unix_now, world_entries, world_location,
};

use roots::{data_root, is_world};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(crate) fn directory() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MW_SAVE_DIR") {
        return Ok(path.into());
    }
    data_root(
        &|k| env::var_os(k),
        cfg!(windows),
        cfg!(target_os = "macos"),
        &|p| p.exists(),
    )
    .ok_or_else(|| mw_ui::i18n::tr("desk.storage.no_save_dir"))
}

/// 一个已有的世界存档。
pub struct SavedWorld {
    pub dir: PathBuf,
    pub modified: std::time::SystemTime,
}

/// 已有的世界，最近游玩的在前。设了 `MW_NO_SAVE` 时没有存档。
/// 旧版本的单一存档目录 `voxel-world` 也算一个世界。
pub fn saved_worlds() -> Vec<SavedWorld> {
    if env::var_os("MW_NO_SAVE").is_some() {
        return Vec::new();
    }
    let Ok(root) = directory() else {
        return Vec::new();
    };
    let mut dirs = vec![root.join("voxel-world")];
    if let Ok(read) = fs::read_dir(root.join("worlds")) {
        dirs.extend(read.flatten().map(|e| e.path()));
    }
    let mut worlds: Vec<_> = dirs
        .into_iter()
        .filter(|d| is_world(d))
        .filter_map(|dir| {
            let modified = fs::metadata(&dir).and_then(|m| m.modified()).ok()?;
            Some(SavedWorld { dir, modified })
        })
        .collect();
    worlds.sort_by_key(|w| std::cmp::Reverse(w.modified));
    worlds
}

/// 给新世界分配一个还不存在的存档目录。设了 `MW_NO_SAVE` 时不存档。
pub fn new_world_dir() -> Option<PathBuf> {
    if env::var_os("MW_NO_SAVE").is_some() {
        return None;
    }
    let worlds = directory().ok()?.join("worlds");
    let stamp = unix_now();
    (0..)
        .map(|n| worlds.join(format!("world-{stamp}-{n}")))
        .find(|d| !d.exists())
}

fn write(dir: &Path, name: &str, contents: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}-{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, dir.join(format!("{name}.json")))
}

/// 玩家物品和游戏模式，放在该世界的存档目录里。没有存档目录时不存。
pub fn save_voxel_player(world: Option<&Path>, text: &str) -> Result<(), String> {
    match world {
        Some(dir) => write(dir, "player", text)
            .map_err(|_| mw_ui::i18n::tr("desk.storage.save_inventory_failed")),
        None => Ok(()),
    }
}

pub fn load_voxel_player(world: Option<&Path>) -> Option<String> {
    fs::read_to_string(world?.join("player.json")).ok()
}

/// 设置文件缺失或损坏时返回默认值，并在后者时把原因交给调用方记录。
pub fn load_settings() -> (mw_ui::Settings, Option<String>) {
    let Ok(dir) = directory() else {
        return (Default::default(), None);
    };
    match fs::read_to_string(dir.join("settings.json")) {
        Err(_) => (Default::default(), None),
        Ok(text) => match mw_ui::Settings::from_json(&text) {
            Ok(settings) => (settings, None),
            Err(e) => (
                Default::default(),
                Some(mw_ui::i18n::tr_args(
                    "desk.storage.settings_unreadable",
                    &[("error", &e.to_string())],
                )),
            ),
        },
    }
}

/// 截图的新文件路径：存档目录下的 `screenshots/`。
pub fn screenshot_path() -> Result<PathBuf, String> {
    screenshot_in(&directory()?, unix_now())
}

/// 在 `root/screenshots/` 里取一个还没用过的文件名：带时间，重名时加序号。
fn screenshot_in(root: &Path, secs: u64) -> Result<PathBuf, String> {
    let dir = root.join("screenshots");
    fs::create_dir_all(&dir).map_err(|_| mw_ui::i18n::tr("desk.storage.screenshot_dir_failed"))?;
    let mut path = dir.join(format!("screenshot-{secs}.png"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("screenshot-{secs}-{n}.png"));
        n += 1;
    }
    Ok(path)
}

#[cfg(test)]
mod shot_tests {
    use super::*;

    #[test]
    fn screenshots_go_under_screenshots_and_never_overwrite() {
        let root = env::temp_dir().join(format!("mw-shot-{}", std::process::id()));
        let first = screenshot_in(&root, 100).unwrap();
        assert_eq!(first, root.join("screenshots/screenshot-100.png"));
        fs::write(&first, b"x").unwrap();
        let second = screenshot_in(&root, 100).unwrap();
        assert_eq!(second, root.join("screenshots/screenshot-100-1.png"));
        let _ = fs::remove_dir_all(&root);
    }
}

pub fn save_settings(settings: &mw_ui::Settings) -> Result<(), String> {
    let dir = directory()?;
    let write = || -> io::Result<()> {
        fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("settings-{}.tmp", std::process::id()));
        fs::write(&temp, settings.to_json())?;
        fs::rename(temp, dir.join("settings.json"))
    };
    write().map_err(|_| mw_ui::i18n::tr("desk.storage.settings_save_failed"))
}

/// Loads the built-in localizer, overlays any `lang/<locale>.txt` files found
/// under `pack_dirs`, and activates `locale_name` (falling back to `zh_cn`).
#[allow(dead_code)] // 国际化接入标题与设置页前暂未使用
pub fn load_localizer(locale_name: &str, pack_dirs: &[&Path]) -> mw_ui::i18n::Localizer {
    let mut loc = mw_ui::i18n::default_localizer();
    let fallback =
        mw_ui::i18n::Locale::parse(mw_ui::i18n::DEFAULT_LOCALE).expect("default locale is valid");
    let active = mw_ui::i18n::Locale::parse(locale_name).unwrap_or_else(|_| fallback.clone());
    let mut targets = vec![fallback.clone()];
    if active != fallback {
        targets.push(active.clone());
    }
    for target in &targets {
        for dir in pack_dirs {
            let path = dir.join("lang").join(format!("{}.txt", target.as_str()));
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(table) = mw_ui::i18n::LangTable::from_text(&text) {
                    loc.load_layer(target, &table);
                }
            }
        }
    }
    loc.set_locale(active);
    loc
}

pub fn fonts(ctx: &egui::Context) {
    let mut paths: Vec<PathBuf> = env::var_os("MW_FONT")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    // 包内字体优先，三个平台统一；找不到才退回系统字体。
    paths.extend(
        [env::current_dir().ok(), env::current_exe().ok()]
            .into_iter()
            .flatten()
            .flat_map(|start| {
                start
                    .ancestors()
                    .map(|d| d.join("assets/fonts/cjk.ttf"))
                    .collect::<Vec<_>>()
            }),
    );
    if let Some(root) = env::var_os("WINDIR") {
        let dir = PathBuf::from(root).join("Fonts");
        paths.extend(
            [
                "msyh.ttc",
                "msyh.ttf",
                "simhei.ttf",
                "simsun.ttc",
                "msjh.ttc",
                "YuGothM.ttc",
            ]
            .map(|f| dir.join(f)),
        );
    }
    let dir = PathBuf::from("/System/Library/Fonts");
    paths.extend(
        [
            "PingFang.ttc",
            "STHeiti Light.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Medium.ttc",
        ]
        .map(|f| dir.join(f)),
    );
    paths.extend(
        [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansSC-Regular.otf",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        ]
        .map(PathBuf::from),
    );
    let Some(bytes) = paths.into_iter().find_map(|p| fs::read(p).ok()) else {
        eprintln!("找不到中文字体：assets/fonts/cjk.ttf 缺失，可用 MW_FONT 指定字体文件。");
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
    for family in fonts.families.values_mut() {
        family.push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bundled_font_loads_and_lays_out_chinese_text() {
        let ctx = egui::Context::default();
        super::fonts(&ctx);
        let _ = ctx.run(Default::default(), |c| {
            let galley = c.fonts(|f| {
                f.layout_no_wrap(
                    "新建世界 继续游戏".into(),
                    egui::FontId::proportional(20.),
                    egui::Color32::WHITE,
                )
            });
            assert!(galley.size().x > 100., "中文字符应有字形宽度");
        });
        assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/fonts/cjk.ttf")
            .is_file());
    }
}
