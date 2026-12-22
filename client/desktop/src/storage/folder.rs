//! 在系统的文件管理器里打开目录。
#![forbid(unsafe_code)]

use std::{fs, path::Path, process::Command};

/// 打开目录；起不来文件管理器时返回带路径和原因的说明。
pub fn open_folder(dir: &Path) -> Result<(), String> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(dir)
        .spawn()
        .map(drop)
        .map_err(|e| failed(dir, &e))
}

/// 打开存档根目录（世界、设置和试玩场景都在它下面），还没有就先建。
pub fn open_save_folder() -> Result<(), String> {
    let dir = super::directory()?;
    fs::create_dir_all(&dir).map_err(|e| failed(&dir, &e))?;
    open_folder(&dir)
}

fn failed(dir: &Path, error: &std::io::Error) -> String {
    mw_ui::i18n::tr_args(
        "desk.storage.open_folder_failed",
        &[
            ("path", &dir.display().to_string()),
            ("reason", &super::reason(error)),
        ],
    )
}
