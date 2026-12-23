//! 世界存档目录管理：列举、健康检查、重命名、复制与二次确认删除。
//!
//! 所有操作均先校验安全的单段世界标识（slug），拒绝路径穿越、控制字符与符号链接。

use crate::backup::{copy_dir_files, list_backups, path_occupied, scan_corrupt};
use crate::error::SaveError;
use std::fs;
use std::io;
use std::path::Path;

/// 存放在 [`crate::WorldMeta::records`] 中的世界显示名键。
pub const RECORD_DISPLAY_NAME: &str = "world.name";

/// 单个世界存档的健康状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldHealth {
    /// 元数据可读，且目录中没有 `.corrupt` 隔离文件。
    Ok,
    /// 元数据可读，但存在已被隔离的损坏文件（排序后的文件名列表）。
    HasCorrupt(Vec<String>),
    /// 元数据缺失或无法解析（附带原因说明）。
    MetaCorrupt(String),
}

/// 世界列表返回的存档摘要信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldSummary {
    /// 存档目录名（安全单段标识）。
    pub slug: String,
    /// 展示名；未设置 [`RECORD_DISPLAY_NAME`] 或为空时回退到 `slug`。
    pub display_name: String,
    /// 世界种子；元数据损坏时为 `None`。
    pub seed: Option<i64>,
    /// 出生点方块坐标；未设置或元数据损坏时为 `None`。
    pub spawn: Option<[i64; 3]>,
    /// 存档健康状态。
    pub health: WorldHealth,
    /// `backups/` 目录中的有效备份数量。
    pub backup_count: usize,
}

fn validate_slug(slug: &str) -> Result<(), SaveError> {
    let invalid = |why: &str| SaveError::Corrupt(format!("世界标识不合法（{why}）：{slug:?}"));
    if slug.is_empty() {
        return Err(invalid("不能为空"));
    }
    if slug == "." || slug == ".." || slug.starts_with('.') {
        return Err(invalid("不能以 '.' 开头"));
    }
    if slug
        .chars()
        .any(|c| c == '/' || c == '\\' || c.is_control())
    {
        return Err(invalid("不能包含路径分隔符或控制字符"));
    }
    Ok(())
}

fn validate_display_name(name: &str) -> Result<(), SaveError> {
    if name.trim().is_empty() {
        return Err(SaveError::Corrupt("世界显示名不能为空".into()));
    }
    Ok(())
}

fn ensure_world_dir(dir: &Path, slug: &str) -> Result<(), SaveError> {
    let meta = fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() {
        return Err(SaveError::Corrupt(format!("目标不是普通目录：{slug}")));
    }
    let has_meta = dir.join("world.txt").try_exists()?;
    if !has_meta && scan_corrupt(dir)?.is_empty() {
        return Err(SaveError::Corrupt(format!(
            "目录不是有效的世界存档：{slug}"
        )));
    }
    Ok(())
}

/// 在 `world_dir` 的世界元数据里写一条记录，其余内容不变。世界必须没有打开。
pub fn set_record(world_dir: &Path, key: &str, value: &str) -> Result<(), SaveError> {
    let mut meta = crate::gens_ops::read_world_meta(world_dir)?;
    meta.records.insert(key.to_owned(), value.to_owned());
    crate::gens_ops::write_world_meta(world_dir, &meta)
}

fn update_display_name(world_dir: &Path, display_name: &str) -> Result<(), SaveError> {
    validate_display_name(display_name)?;
    set_record(world_dir, RECORD_DISPLAY_NAME, display_name)
}

fn summarize_world(dir: &Path, slug: &str) -> Result<Option<WorldSummary>, SaveError> {
    let meta_path = dir.join("world.txt");
    let has_meta = meta_path.try_exists()?;
    let corrupt = scan_corrupt(dir)?;
    if !has_meta && corrupt.is_empty() {
        return Ok(None);
    }
    let backup_count = list_backups(dir)?.len();
    if !has_meta {
        return Ok(Some(WorldSummary {
            slug: slug.to_owned(),
            display_name: slug.to_owned(),
            seed: None,
            spawn: None,
            health: WorldHealth::MetaCorrupt("缺少 world.txt".into()),
            backup_count,
        }));
    }
    let parsed = crate::gens_ops::read_world_meta(dir);
    match parsed {
        Ok(meta) => {
            let display_name = meta
                .records
                .get(RECORD_DISPLAY_NAME)
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| slug.to_owned());
            let health = if corrupt.is_empty() {
                WorldHealth::Ok
            } else {
                WorldHealth::HasCorrupt(corrupt)
            };
            Ok(Some(WorldSummary {
                slug: slug.to_owned(),
                display_name,
                seed: Some(meta.seed),
                spawn: meta.spawn,
                health,
                backup_count,
            }))
        }
        Err(e) => Ok(Some(WorldSummary {
            slug: slug.to_owned(),
            display_name: slug.to_owned(),
            seed: None,
            spawn: None,
            health: WorldHealth::MetaCorrupt(e.to_string()),
            backup_count,
        })),
    }
}

/// 列出 `root` 下的所有世界存档摘要，按 `slug` 升序排列。
///
/// 跳过非目录、非法标识以及既无 `world.txt` 也无 `.corrupt` 文件的空目录；
/// 元数据损坏或含 `.corrupt` 的世界会被显式标记在 [`WorldSummary::health`] 中。
/// 若 `root` 不存在则返回空列表。
pub fn list_worlds(root: &Path) -> Result<Vec<WorldSummary>, SaveError> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut worlds = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let os_name = entry.file_name();
        let Some(slug) = os_name.to_str() else {
            continue;
        };
        if validate_slug(slug).is_err() {
            continue;
        }
        if let Some(summary) = summarize_world(&entry.path(), slug)? {
            worlds.push(summary);
        }
    }
    worlds.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(worlds)
}

/// 重命名世界目录，并可选原子更新 `world.txt` 中的 [`RECORD_DISPLAY_NAME`]。
///
/// 当 `slug == new_slug` 时仅原地更新显示名；目标目录已存在时返回错误。
pub fn rename_world(
    root: &Path,
    slug: &str,
    new_slug: &str,
    display_name: Option<&str>,
) -> Result<(), SaveError> {
    validate_slug(slug)?;
    validate_slug(new_slug)?;
    if let Some(name) = display_name {
        validate_display_name(name)?;
    }
    let src = root.join(slug);
    ensure_world_dir(&src, slug)?;
    if slug == new_slug {
        if let Some(name) = display_name {
            update_display_name(&src, name)?;
        }
        return Ok(());
    }
    let dst = root.join(new_slug);
    if path_occupied(&dst)? {
        return Err(SaveError::Corrupt(format!("目标世界已存在：{new_slug}")));
    }
    fs::rename(&src, &dst)?;
    if let Some(name) = display_name {
        if let Err(e) = update_display_name(&dst, name) {
            let _ = fs::rename(&dst, &src);
            return Err(e);
        }
    }
    Ok(())
}

/// 复制世界存档到 `dst_slug`（排除 `backups/` 与临时文件），并可选更新显示名。
///
/// 先写入同级隐藏临时目录，完成后原子改名；任一步骤失败都会清理临时目录。
pub fn copy_world(
    root: &Path,
    src_slug: &str,
    dst_slug: &str,
    display_name: Option<&str>,
) -> Result<(), SaveError> {
    validate_slug(src_slug)?;
    validate_slug(dst_slug)?;
    if let Some(name) = display_name {
        validate_display_name(name)?;
    }
    if src_slug == dst_slug {
        return Err(SaveError::Corrupt(format!("目标世界已存在：{dst_slug}")));
    }
    let src = root.join(src_slug);
    ensure_world_dir(&src, src_slug)?;
    let dst = root.join(dst_slug);
    if path_occupied(&dst)? {
        return Err(SaveError::Corrupt(format!("目标世界已存在：{dst_slug}")));
    }
    let tmp = root.join(format!(".tmp-copy-{dst_slug}-{}", std::process::id()));
    if path_occupied(&tmp)? {
        fs::remove_dir_all(&tmp)?;
    }
    fs::create_dir(&tmp)?;
    let res = (|| {
        copy_dir_files(&src, &tmp, None, false)?;
        crate::backup_dirs::copy_subdirs(&src, &tmp)?;
        if let Some(name) = display_name {
            update_display_name(&tmp, name)?;
        }
        fs::rename(&tmp, &dst).map_err(SaveError::from)
    })();
    if res.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    res
}

/// 删除世界目录。必须提供与 `slug` 完全一致的 `confirm_slug` 作为二次确认。
///
/// 为防止误删非存档目录，目标必须不是符号链接且包含 `world.txt` 或 `.corrupt` 文件。
pub fn delete_world(root: &Path, slug: &str, confirm_slug: &str) -> Result<(), SaveError> {
    validate_slug(slug)?;
    if slug != confirm_slug {
        return Err(SaveError::Corrupt(
            "确认标识与目标世界不一致，取消删除".into(),
        ));
    }
    let dir = root.join(slug);
    ensure_world_dir(&dir, slug)?;
    fs::remove_dir_all(&dir)?;
    Ok(())
}
