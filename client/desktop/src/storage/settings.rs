//! `settings.json` 的读写。首选位置写不了时换到另一个用户目录；两处都写不了时，
//! 把这份设置记在内存里，本次游戏内重新读设置仍用它。
#![forbid(unsafe_code)]

use super::{directory, fallback, first_run, reason};
use mw_ui::i18n::tr_args;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

const FILE: &str = "settings.json";

/// 没能写盘的设置：(首选目录, 内容)。写成功后清掉。
static UNSAVED: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);
/// “改存到别处”每次运行只提示一次。
static MOVED_TOLD: AtomicBool = AtomicBool::new(false);

fn unsaved() -> std::sync::MutexGuard<'static, Option<(PathBuf, String)>> {
    UNSAVED.lock().unwrap_or_else(|e| e.into_inner())
}

/// 读原样设置；缺失时给默认值，损坏时给默认值和原因。
pub(super) fn read_settings() -> (mw_ui::Settings, Option<String>) {
    let Ok(dir) = directory() else {
        return (Default::default(), None);
    };
    let pending = unsaved().as_ref().filter(|(d, _)| *d == dir).cloned();
    let text = match pending {
        Some((_, text)) => Some(text),
        None => newest(&[Some(dir), fallback()]),
    };
    match text.map(|t| mw_ui::Settings::from_json(&t)) {
        None => (first_run::settings(cfg!(target_os = "android")), None),
        Some(Ok(settings)) => (settings, None),
        Some(Err(e)) => (
            Default::default(),
            Some(tr_args(
                "desk.storage.settings_unreadable",
                &[("error", &e.to_string())],
            )),
        ),
    }
}

/// 几个目录里最近写过、且读得出来的那份设置。
fn newest(dirs: &[Option<PathBuf>]) -> Option<String> {
    dirs.iter()
        .flatten()
        .filter_map(|dir| {
            let path = dir.join(FILE);
            let text = fs::read_to_string(&path).ok()?;
            let time = fs::metadata(&path).and_then(|m| m.modified()).ok();
            Some((time, text))
        })
        // 时间相同时取靠前的首选目录。
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
        .map(|(_, text)| text)
}

/// 写设置。`Ok(Some(_))` 是要告诉玩家的话（已改存到别处）；
/// `Err` 带着路径和系统给出的原因。
pub fn save_settings(settings: &mw_ui::Settings) -> Result<Option<String>, String> {
    let dir = directory()?;
    let json = settings.to_json();
    let moved = save_to(&dir, fallback().as_deref(), &json);
    let mut pending = unsaved();
    match moved {
        Ok(moved) => {
            *pending = None;
            Ok(moved.filter(|_| !MOVED_TOLD.swap(true, Ordering::Relaxed)))
        }
        Err(message) => {
            *pending = Some((dir, json));
            Err(message)
        }
    }
}

fn save_to(dir: &Path, other: Option<&Path>, json: &str) -> Result<Option<String>, String> {
    let Err(first) = write(dir, json) else {
        return Ok(None);
    };
    let path = dir.join(FILE).display().to_string();
    let why = reason(&first);
    match other {
        Some(other) if write(other, json).is_ok() => Ok(Some(tr_args(
            "desk.storage.settings_saved_elsewhere",
            &[
                ("path", &path),
                ("reason", &why),
                ("fallback", &other.join(FILE).display().to_string()),
            ],
        ))),
        _ => Err(tr_args(
            "desk.storage.settings_save_failed",
            &[("path", &path), ("reason", &why)],
        )),
    }
}

/// 先写临时文件再改名。改名可能撞上杀毒或同步软件短暂占用，隔一会儿再试两次。
fn write(dir: &Path, json: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("settings-{}.tmp", std::process::id()));
    fs::write(&temp, json)?;
    let mut result = fs::rename(&temp, dir.join(FILE));
    for _ in 0..2 {
        if result.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(30));
        result = fs::rename(&temp, dir.join(FILE));
    }
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mw-set-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_unwritable_directory_moves_settings_to_the_fallback() {
        let root = root("move");
        // 首选目录的位置上是个普通文件，建目录必然失败。
        let blocked = root.join("blocked");
        fs::write(&blocked, b"x").unwrap();
        let other = root.join("other");
        let note = save_to(&blocked, Some(&other), "new").unwrap().unwrap();
        assert!(
            note.contains(&blocked.join(FILE).display().to_string()),
            "{note}"
        );
        assert!(
            note.contains(&other.join(FILE).display().to_string()),
            "{note}"
        );
        assert_eq!(newest(&[Some(blocked), Some(other)]), Some("new".into()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn failure_names_the_path_and_leaves_no_temp_file() {
        let root = root("fail");
        // 目标名上是个非空目录，改名必然失败。
        fs::create_dir_all(root.join(FILE).join("x")).unwrap();
        let message = save_to(&root, None, "new").unwrap_err();
        assert!(
            message.contains(&root.join(FILE).display().to_string()),
            "{message}"
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}
