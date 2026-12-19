//! 启动与切换时的本地化装配：从内置语言表出发，叠加资源包 `lang/*.txt`，并同步界面与聊天模块。

use mw_ui::i18n::{build_localizer, LangTable, Locale, Localizer};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Loads the built-in localizer, overlays any `lang/*.txt` files found under
/// `pack_dirs` (in directory order, sorted by filename), and activates
/// `locale_name` (falling back to `zh_cn` when invalid). Missing keys still
/// fall back to `zh_cn`.
pub fn load_localizer(locale_name: &str, pack_dirs: &[&Path]) -> Localizer {
    let mut overlays = Vec::new();
    for dir in pack_dirs {
        let lang_dir = dir.join("lang");
        let Ok(read) = fs::read_dir(&lang_dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("txt"))
            .collect();
        files.sort();
        for path in files {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(target) = Locale::parse(stem) else {
                continue;
            };
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(table) = LangTable::from_text(&text) {
                    overlays.push((target, table));
                }
            }
        }
    }
    let refs: Vec<(&Locale, &LangTable)> = overlays.iter().map(|(l, t)| (l, t)).collect();
    build_localizer(locale_name, &refs)
}

/// Loads built-in and active pack `lang/*.txt` catalogs and installs them into
/// `mw_ui::i18n`, `mw_chat::i18n`, and `mw_play::i18n`.
pub fn apply_locale(locale_name: &str) {
    let dirs: Vec<PathBuf> = crate::voxel_pack::pack_dir().into_iter().collect();
    let refs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    let loc = load_localizer(locale_name, &refs);
    mw_ui::i18n::install(loc.clone());
    mw_chat::i18n::install(loc.clone());
    mw_play::i18n::install(loc);
}

/// Switches the active locale on `mw_ui::i18n`, `mw_chat::i18n`, and
/// `mw_play::i18n` without re-reading disk, keeping already-loaded pack
/// overlays intact.
pub fn sync_locale(locale_name: &str) {
    mw_ui::i18n::sync_locale(locale_name);
    let _ = mw_chat::i18n::set_locale(locale_name);
    let _ = mw_play::i18n::set_locale(locale_name);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_pack(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("mw-locale-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("lang")).unwrap();
        dir
    }

    #[test]
    fn saved_english_locale_activates_on_load() {
        let settings = mw_ui::Settings::from_json(r#"{"locale":"en_us"}"#).unwrap();
        let loc = load_localizer(&settings.locale, &[]);
        assert_eq!(loc.locale().as_str(), "en_us");
        assert_eq!(loc.tr_peek("ui.title.new_world"), "New World");
    }

    #[test]
    fn pack_lang_overlay_overrides_builtin_and_missing_keys_fallback() {
        let base = temp_pack("base");
        let extra = temp_pack("extra");
        fs::write(base.join("lang/en_us.txt"), "ui.title.new_world = Begin\n").unwrap();
        fs::write(
            base.join("lang/zh_cn.txt"),
            "custom.only_zh = 默认中文回退\n",
        )
        .unwrap();
        fs::write(
            extra.join("lang/en_us.txt"),
            "ui.title.new_world = Override Again\n",
        )
        .unwrap();

        let loc = load_localizer("en_us", &[&base, &extra]);
        assert_eq!(loc.tr_peek("ui.title.new_world"), "Override Again");
        assert_eq!(loc.tr_peek("ui.title.settings"), "Settings");
        assert_eq!(loc.tr_peek("custom.only_zh"), "默认中文回退");

        let mut custom = load_localizer("fr_fr", &[&base]);
        assert_eq!(custom.locale().as_str(), "fr_fr");
        assert_eq!(custom.tr("ui.title.new_world"), "新建世界");

        let invalid = load_localizer("bad-locale!", &[]);
        assert_eq!(invalid.locale().as_str(), "zh_cn");

        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_dir_all(extra);
    }
}
