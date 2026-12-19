//! 启动与切换时的本地化装配：从内置语言表出发，叠加资源包 `lang/*.txt`，供界面、聊天和游玩模块共用。

use mw_ui::i18n::{build_localizer, LangTable, Locale, Localizer};
use std::{fs, path::Path};

fn read_layer(path: &Path) -> Result<(Locale, LangTable), String> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("文件名不是有效的 UTF-8")?;
    let target = Locale::parse(stem)?;
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    Ok((target, LangTable::from_text(&text)?))
}

/// 按资源包顺序和文件名顺序加载覆盖层。单个文件失败不影响其余语言。
fn read_layers(pack_dirs: &[&Path], mut warn: impl FnMut(&Path, &str)) -> Vec<(Locale, LangTable)> {
    let mut overlays = Vec::new();
    for dir in pack_dirs {
        let lang_dir = dir.join("lang");
        let read = match fs::read_dir(&lang_dir) {
            Ok(read) => read,
            // 资源包可以不提供语言目录。
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                warn(&lang_dir, &e.to_string());
                continue;
            }
        };
        let mut files = Vec::new();
        for entry in read {
            match entry {
                Ok(entry) => {
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "txt") {
                        match path.metadata() {
                            Ok(meta) if meta.is_file() => files.push(path),
                            Ok(_) => (),
                            Err(e) => warn(&path, &e.to_string()),
                        }
                    }
                }
                Err(e) => warn(&lang_dir, &e.to_string()),
            }
        }
        files.sort();
        for path in files {
            match read_layer(&path) {
                Ok(layer) => overlays.push(layer),
                Err(e) => warn(&path, &e),
            }
        }
    }
    overlays
}

/// 在内置语言表上叠加资源包，语言标识无效或缺键时回退到简体中文。
fn load_localizer(locale_name: &str, pack_dirs: &[&Path]) -> Localizer {
    let overlays = read_layers(pack_dirs, |path, reason| {
        crate::diag::log(
            mw_telemetry::Level::Warn,
            "mw_desktop::locale",
            &format!("跳过资源包语言文件 {}，原因为 {reason}", path.display()),
        );
    });
    let refs: Vec<(&Locale, &LangTable)> = overlays.iter().map(|(l, t)| (l, t)).collect();
    build_localizer(locale_name, &refs)
}

/// 一次安装内置词条和资源包覆盖层，供全部客户端模块使用。
pub fn apply_locale(locale_name: &str) {
    let dir = crate::voxel_pack::pack_dir();
    let pack = dir.as_deref();
    mw_ui::i18n::install(load_localizer(locale_name, pack.as_slice()));
}

/// 切换共享语言，保留已加载的资源包覆盖层。
pub use mw_ui::i18n::sync_locale;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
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
    fn bad_files_warn_individually_and_valid_layers_survive() {
        let pack = temp_pack("warnings");
        let lang = pack.join("lang");
        fs::write(lang.join("de_de.txt"), [0xff]).unwrap();
        fs::write(lang.join("en_us.txt"), "broken line").unwrap();
        fs::write(lang.join("zh_cn.txt"), "test.key = 有效").unwrap();
        let mut warnings = Vec::new();
        let layers = read_layers(&[&pack, &pack.join("absent")], |path, reason| {
            warnings.push((path.to_owned(), reason.to_owned()));
        });
        fs::remove_dir_all(&pack).unwrap();
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0].0, lang.join("de_de.txt"));
        assert!(!warnings[0].1.is_empty());
        assert_eq!(warnings[1].0, lang.join("en_us.txt"));
        assert!(warnings[1].1.contains("line 1"));
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].1.get("test.key"), Some("有效"));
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
