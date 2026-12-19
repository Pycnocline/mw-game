//! 世界存档备份、损坏文件扫描与快照恢复。
//!
//! 本模块不调用墙钟或线程，所有时间戳与保留策略均由调用方显式传入。
//! 备份目录位于 `<world_dir>/backups/`，支持常规滚动备份 `b.<stamp>` 与
//! 恢复前安全快照 `pre-restore.<stamp>`。

use crate::error::SaveError;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// 存档目录下存放备份快照的子目录名。
pub const BACKUPS_DIR: &str = "backups";

const REGULAR_PREFIX: &str = "b.";
const PRE_RESTORE_PREFIX: &str = "pre-restore.";

/// 判断文件名是否属于写入过程产生的临时文件。
pub(crate) fn is_temp_name(name: &str) -> bool {
    if name.starts_with(".tmp") {
        return true;
    }
    match name.rsplit_once('.') {
        Some((_, ext)) => ext
            .strip_prefix("tmp")
            .is_some_and(|rest| rest.is_empty() || rest.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// 判断路径是否已被占用（包括悬空符号链接）。
pub(crate) fn path_occupied(path: &Path) -> Result<bool, SaveError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// 通过同目录临时文件、`sync_all` 和原子改名写入文件内容。
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| SaveError::Corrupt(format!("目标路径无效：{}", path.display())))?;
    let tmp = parent.join(format!(".tmp-{file_name}-{}", std::process::id()));
    let res = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res.map_err(SaveError::from)
}

fn copy_file_synced(src: &Path, dst: &Path) -> Result<(), SaveError> {
    let mut reader = fs::File::open(src)?;
    let mut writer = fs::File::create(dst)?;
    io::copy(&mut reader, &mut writer)?;
    writer.sync_all()?;
    Ok(())
}

/// 复制目录顶层的普通存档文件，跳过 `backups/`、临时文件与符号链接。
/// 代文件布局的备份只含当前代文件；`only` 为 `None` 时复制全部。
pub(crate) fn copy_dir_files(
    src: &Path,
    dst: &Path,
    only: Option<&std::collections::BTreeSet<String>>,
) -> Result<(), SaveError> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if name == BACKUPS_DIR || is_temp_name(name) || only.is_some_and(|o| !o.contains(name)) {
            continue;
        }
        copy_file_synced(&entry.path(), &dst.join(name))?;
    }
    Ok(())
}

fn parse_digits(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn parse_backup_entry(name: &str) -> Option<(u8, u64)> {
    if let Some(rest) = name.strip_prefix(REGULAR_PREFIX) {
        parse_digits(rest).map(|stamp| (0, stamp))
    } else if let Some(rest) = name.strip_prefix(PRE_RESTORE_PREFIX) {
        parse_digits(rest).map(|stamp| (1, stamp))
    } else {
        None
    }
}

fn snapshot_into(world_dir: &Path, backups_dir: &Path, name: &str) -> Result<(), SaveError> {
    let final_dir = backups_dir.join(name);
    if path_occupied(&final_dir)? {
        return Err(SaveError::Corrupt(format!("备份已存在：{name}")));
    }
    let tmp_dir = backups_dir.join(format!("{name}.tmp"));
    if path_occupied(&tmp_dir)? {
        fs::remove_dir_all(&tmp_dir)?;
    }
    fs::create_dir(&tmp_dir)?;
    let res = (|| {
        copy_dir_files(
            world_dir,
            &tmp_dir,
            crate::gens::current_files(world_dir).as_ref(),
        )?;
        fs::rename(&tmp_dir, &final_dir).map_err(SaveError::from)
    })();
    if res.is_err() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    res
}

fn prune_regular_backups(backups_dir: &Path, keep_last: usize) -> Result<(), SaveError> {
    let mut regular = Vec::new();
    for entry in fs::read_dir(backups_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if let Some((0, stamp)) = parse_backup_entry(name) {
            regular.push((stamp, name.to_owned()));
        }
    }
    regular.sort_by_key(|(stamp, _)| *stamp);
    let drop_count = regular.len().saturating_sub(keep_last);
    for (_, old_name) in regular.into_iter().take(drop_count) {
        fs::remove_dir_all(backups_dir.join(old_name))?;
    }
    Ok(())
}

/// 扫描世界目录中已隔离的 `.corrupt` 普通文件，返回排序后的文件名列表。
pub fn scan_corrupt(world_dir: &Path) -> Result<Vec<String>, SaveError> {
    let mut found = Vec::new();
    for entry in fs::read_dir(world_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if name.ends_with(".corrupt") {
            found.push(name.to_owned());
        }
    }
    found.sort();
    Ok(found)
}

/// 列出 `backups/` 中有效的 `b.<stamp>` 与 `pre-restore.<stamp>` 目录名，按时间戳数值升序排列。
///
/// 若 `backups/` 尚不存在则返回空列表，临时目录会被自动忽略。
pub fn list_backups(world_dir: &Path) -> Result<Vec<String>, SaveError> {
    let backups_dir = world_dir.join(BACKUPS_DIR);
    let entries = match fs::read_dir(&backups_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut items = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if let Some((kind, stamp)) = parse_backup_entry(name) {
            items.push((stamp, kind, name.to_owned()));
        }
    }
    items.sort();
    Ok(items.into_iter().map(|(_, _, name)| name).collect())
}

/// 创建一次常规备份 `backups/b.<stamp>`，返回备份目录名。
///
/// 复制除 `backups/` 和临时文件外的所有普通存档文件到 `backups/b.<stamp>.tmp`，完成后原子改名。
/// 当 `keep_last > 0` 时，按时间戳数值裁剪最旧的 `b.<stamp>` 目录（不影响 `pre-restore.*`）。
/// 若缺少 `world.txt` 或目标时间戳已存在，则直接返回错误。
pub fn create_backup(world_dir: &Path, stamp: u64, keep_last: usize) -> Result<String, SaveError> {
    let meta_path = world_dir.join("world.txt");
    let has_meta = fs::symlink_metadata(&meta_path)
        .map(|m| m.file_type().is_file())
        .unwrap_or(false);
    if !has_meta {
        return Err(SaveError::Corrupt("缺少 world.txt，无法创建备份".into()));
    }
    let backups_dir = world_dir.join(BACKUPS_DIR);
    fs::create_dir_all(&backups_dir)?;
    let name = format!("{REGULAR_PREFIX}{stamp}");
    snapshot_into(world_dir, &backups_dir, &name)?;
    if keep_last > 0 {
        prune_regular_backups(&backups_dir, keep_last)?;
    }
    Ok(name)
}

/// 从指定备份恢复世界存档，返回恢复前自动创建的 `pre-restore.<restore_stamp>` 备份名。
///
/// 执行顺序：
/// 1. 校验备份名合法性并拒绝路径穿越与符号链接，确认备份内包含 `world.txt`；
/// 2. 将当前实时文件快照到 `backups/pre-restore.<restore_stamp>`（同名存在则失败）；
/// 3. 删除实时目录中的普通存档文件与 `.corrupt` 标记（保留 `backups/`）；
/// 4. 将备份中的文件逐个原子写回世界目录。
pub fn restore_backup(
    world_dir: &Path,
    backup_name: &str,
    restore_stamp: u64,
) -> Result<String, SaveError> {
    if parse_backup_entry(backup_name).is_none() {
        return Err(SaveError::Corrupt(format!("备份名不合法：{backup_name}")));
    }
    let backups_dir = world_dir.join(BACKUPS_DIR);
    let src_dir = backups_dir.join(backup_name);
    let is_real_dir = fs::symlink_metadata(&src_dir)
        .map(|m| m.file_type().is_dir())
        .unwrap_or(false);
    if !is_real_dir {
        return Err(SaveError::Corrupt(format!("备份不存在：{backup_name}")));
    }
    let has_meta = fs::symlink_metadata(src_dir.join("world.txt"))
        .map(|m| m.file_type().is_file())
        .unwrap_or(false);
    if !has_meta {
        return Err(SaveError::Corrupt(format!(
            "备份不完整，缺少 world.txt：{backup_name}"
        )));
    }

    let pre_name = format!("{PRE_RESTORE_PREFIX}{restore_stamp}");
    snapshot_into(world_dir, &backups_dir, &pre_name)?;

    for entry in fs::read_dir(world_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let os_name = entry.file_name();
        if os_name == BACKUPS_DIR {
            continue;
        }
        fs::remove_file(entry.path())?;
    }

    let mut names = Vec::new();
    for entry in fs::read_dir(&src_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if name == BACKUPS_DIR || is_temp_name(name) {
            continue;
        }
        names.push(name.to_owned());
    }
    names.sort_by_key(|n| n == "world.txt");
    for name in names {
        let bytes = fs::read(src_dir.join(&name))?;
        write_atomic(&world_dir.join(&name), &bytes)?;
    }

    Ok(pre_name)
}
