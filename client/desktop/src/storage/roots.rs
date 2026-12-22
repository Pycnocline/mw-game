//! 存档根目录的平台选择与存档目录判定。

use std::path::{Path, PathBuf};

/// 按平台选数据根目录：Windows 用 LOCALAPPDATA，macOS 用 Library/Application Support，
/// 其他系统用 XDG_DATA_HOME（缺省 ~/.local/share）。Linux 旧版本误用了 macOS 路径，
/// 新路径还不存在而旧路径已有存档时继续用旧路径，避免“丢档”。
pub(super) fn data_root(
    var: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    windows: bool,
    macos: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let home = || var("HOME").map(PathBuf::from);
    let mac = || home().map(|h| h.join("Library/Application Support/mw-game"));
    if windows {
        return var("LOCALAPPDATA").map(|p| PathBuf::from(p).join("mw-game"));
    }
    if macos {
        return mac();
    }
    let xdg = var("XDG_DATA_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".local/share")))
        .map(|p| p.join("mw-game"))?;
    match mac() {
        Some(old) if !exists(&xdg) && exists(&old) => Some(old),
        _ => Some(xdg),
    }
}

/// 设置的备用目录，和 [`data_root`] 不在同一处：Windows 用 APPDATA，
/// macOS 用 `~/.mw-game`，其他系统用 XDG_CONFIG_HOME（缺省 ~/.config）。
pub(super) fn fallback_root(
    var: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    windows: bool,
    macos: bool,
) -> Option<PathBuf> {
    let home = || var("HOME").map(PathBuf::from);
    if windows {
        return var("APPDATA").map(|p| PathBuf::from(p).join("mw-game"));
    }
    if macos {
        return home().map(|h| h.join(".mw-game"));
    }
    var("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".config")))
        .map(|p| p.join("mw-game"))
}

/// 可以继续的存档目录必须含 `world.txt`；空目录或别的东西不算。
pub(super) fn is_world(dir: &Path) -> bool {
    dir.is_dir() && dir.join("world.txt").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| (*v).into())
        }
    }

    #[test]
    fn linux_uses_xdg_then_home_local_share() {
        let none = |_: &Path| false;
        let xdg = env(&[("HOME", "/h"), ("XDG_DATA_HOME", "/x")]);
        assert_eq!(
            data_root(&xdg, false, false, &none),
            Some("/x/mw-game".into())
        );
        let home = env(&[("HOME", "/h")]);
        assert_eq!(
            data_root(&home, false, false, &none),
            Some("/h/.local/share/mw-game".into())
        );
    }

    #[test]
    fn linux_keeps_legacy_macos_path_only_when_it_alone_has_saves() {
        let home = env(&[("HOME", "/h")]);
        let old = |p: &Path| p == Path::new("/h/Library/Application Support/mw-game");
        assert_eq!(
            data_root(&home, false, false, &old),
            Some("/h/Library/Application Support/mw-game".into())
        );
        let both = |_: &Path| true;
        assert_eq!(
            data_root(&home, false, false, &both),
            Some("/h/.local/share/mw-game".into())
        );
    }

    #[test]
    fn macos_and_windows_keep_their_paths() {
        let home = env(&[("HOME", "/h"), ("LOCALAPPDATA", "C:/L")]);
        let none = |_: &Path| false;
        assert_eq!(
            data_root(&home, false, true, &none),
            Some("/h/Library/Application Support/mw-game".into())
        );
        assert_eq!(
            data_root(&home, true, false, &none),
            Some("C:/L/mw-game".into())
        );
    }

    #[test]
    fn the_fallback_differs_from_the_data_root_on_every_platform() {
        let vars = env(&[
            ("HOME", "/h"),
            ("LOCALAPPDATA", "C:/L"),
            ("APPDATA", "C:/R"),
        ]);
        for (windows, macos) in [(true, false), (false, true), (false, false)] {
            let main = data_root(&vars, windows, macos, &|_| false);
            let other = fallback_root(&vars, windows, macos);
            assert!(other.is_some() && other != main);
        }
    }

    #[test]
    fn only_directories_with_world_txt_count_as_worlds() {
        let root = std::env::temp_dir().join(format!("mw-roots-{}", std::process::id()));
        let empty = root.join("empty");
        let real = root.join("real");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("world.txt"), "seed 1\n").unwrap();
        assert!(!is_world(&empty));
        assert!(is_world(&real));
        let _ = std::fs::remove_dir_all(&root);
    }
}
