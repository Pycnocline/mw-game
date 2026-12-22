mod first_run;
mod folder;
mod locale;
mod player;
mod roots;
mod settings;
mod worlds;

pub use folder::{open_folder, open_save_folder};
pub use locale::{apply_locale, sync_locale};
pub use player::quarantine_corrupt_player;
pub use settings::save_settings;
pub use worlds::{
    continue_candidates, copy_world_slug, format_skipped_notice, selected_world_dir,
    unique_backup_stamp, unix_now, world_entries, world_location,
};

use roots::{data_root, fallback_root, is_world};
use settings::read_settings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// 存档根。实验版在它下面另开 `lab`，不碰滚动版的世界和设置。
pub(crate) fn directory() -> Result<PathBuf, String> {
    let root = base_directory()?;
    Ok(if cfg!(feature = "lab") {
        root.join("lab")
    } else {
        root
    })
}

/// 首选存档根写不了时放设置的地方。指定了 `MW_SAVE_DIR` 时只用指定的目录。
fn fallback() -> Option<PathBuf> {
    if env::var_os("MW_SAVE_DIR").is_some() {
        return None;
    }
    let root = fallback_root(
        &|k| env::var_os(k),
        cfg!(windows),
        cfg!(target_os = "macos"),
    )?;
    Some(if cfg!(feature = "lab") {
        root.join("lab")
    } else {
        root
    })
}

/// 写盘失败的原因：常见两类给出说明，后面总带系统原话。
fn reason(error: &io::Error) -> String {
    let key = match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "desk.storage.reason_denied"
        }
        io::ErrorKind::StorageFull => "desk.storage.reason_full",
        _ => return error.to_string(),
    };
    mw_ui::i18n::tr_args(key, &[("error", &error.to_string())])
}

fn base_directory() -> Result<PathBuf, String> {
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

/// 功能试玩场景的存档目录。放在 `worlds/` 之外，不进世界列表和“继续游戏”。
#[cfg(feature = "trials")]
pub fn trial_dir(id: &str) -> Result<PathBuf, String> {
    Ok(directory()?.join("trials").join(id))
}

/// 设置文件缺失或损坏时返回默认值，并在后者时把原因交给调用方记录。
pub fn load_settings() -> (mw_ui::Settings, Option<String>) {
    let (mut settings, problem) = read_settings();
    crate::extensions::build().install(settings.keys.keymap_mut());
    fill_appearance(&mut settings.appearance);
    settings.upscale.xess_installed = mw_graphics::xess_installed();
    (settings, problem)
}

/// 系统是否深色模式，建窗口时记下；界面明暗选“跟随系统”时用。
pub static SYSTEM_DARK: AtomicBool = AtomicBool::new(false);

fn fill_appearance(a: &mut mw_ui::settings::Appearance) {
    a.pack_modern = crate::voxel_pack::modern_ui();
    a.system_dark = SYSTEM_DARK.load(Ordering::Relaxed);
}

/// 设置里选的材质包。
pub fn block_pack() -> mw_ui::settings::BlockPack {
    read_settings().0.block_pack
}

/// 截图的新文件路径：存档目录下的 `screenshots/`。
pub fn screenshot_path() -> Result<PathBuf, String> {
    screenshot_in(&directory()?, unix_now())
}

/// 在 `root/screenshots/` 里取一个还没用过的文件名：带时间，重名时加序号。
fn screenshot_in(root: &Path, secs: u64) -> Result<PathBuf, String> {
    let dir = root.join("screenshots");
    fs::create_dir_all(&dir).map_err(|e| {
        mw_ui::i18n::tr_args(
            "desk.storage.screenshot_dir_failed",
            &[
                ("path", &dir.display().to_string()),
                ("reason", &reason(&e)),
            ],
        )
    })?;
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

/// 按键方案文件的位置。
pub fn keymap_path() -> Option<PathBuf> {
    Some(directory().ok()?.join("keymap.json"))
}

/// 写按键方案；失败时给出原因。
pub fn write_keymap(path: &Path, text: &str) -> Result<(), String> {
    let write = || {
        fs::create_dir_all(path.parent().unwrap_or(path))?;
        fs::write(path, text)
    };
    write().map_err(|e| reason(&e))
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
        let _ = ctx.run_ui(Default::default(), |root| {
            let c = root.ctx();
            let galley = c.fonts_mut(|f| {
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
