//! 世界目录下随备份走的子目录。顶层文件另由代清单筛选，这里整份拷贝。

use crate::backup::is_temp_name;
use crate::error::SaveError;
use crate::generation::{DirIo, SaveIo};
use std::fs;
use std::path::Path;

/// 属于世界状态的子目录：文件后端的玩家分片、交接日志、网页控制台状态。
const SUBDIRS: [&str; 3] = ["players", "journal", "web"];

fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir())
}

/// 拷贝一棵目录树并落盘。临时文件与符号链接跳过。子目录里的文件可能原地追加，不做硬链接。
fn copy_tree(src: &Path, dst: &Path) -> Result<(), SaveError> {
    fs::create_dir(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let (kind, name) = (entry.file_type()?, entry.file_name());
        let target = dst.join(&name);
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() && !name.to_str().is_some_and(is_temp_name) {
            fs::copy(entry.path(), &target)?;
            fs::File::options().write(true).open(&target)?.sync_all()?;
        }
    }
    DirIo::new(dst)?.fsync_dir()
}

/// 把 `src` 里存在的状态子目录拷进 `dst`。
pub(crate) fn copy_subdirs(src: &Path, dst: &Path) -> Result<(), SaveError> {
    for name in SUBDIRS {
        let from = src.join(name);
        if real_dir(&from) {
            copy_tree(&from, &dst.join(name))?;
        }
    }
    Ok(())
}

/// 用备份里的状态子目录替换世界里的同名目录。备份里没有的目录保持原样。
pub(crate) fn restore_subdirs(backup: &Path, world: &Path) -> Result<(), SaveError> {
    for name in SUBDIRS {
        let (from, to) = (backup.join(name), world.join(name));
        if !real_dir(&from) {
            continue;
        }
        if real_dir(&to) {
            fs::remove_dir_all(&to)?;
        }
        copy_tree(&from, &to)?;
    }
    Ok(())
}
