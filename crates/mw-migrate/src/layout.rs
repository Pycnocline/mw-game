//! 旧布局到代文件布局的升级：先备份，再导入成第 1 代并换上 `world.txt` 桩。
//!
//! 与按版本迁移的 [`crate::migrate`] 分开：这里改变的是目录布局而不是单个文件的格式。
//! 调用方须持有存档锁（[`crate::SaveLock`]）。如果旧存档还需要按版本迁移，先跑
//! [`crate::open_or_upgrade`] 一类的版本迁移，再升级布局。崩溃后重跑会接着完成。

use crate::MigrateError;
use mw_save::generation::{import_legacy, LegacyImport};
use mw_save::GENERATIONAL_STUB;
use std::path::Path;

/// 升级结果。
#[derive(Debug, PartialEq, Eq)]
pub struct LayoutReport {
    /// 升级前创建的备份目录名；本来就是代文件布局时没有。
    pub backup: Option<String>,
    /// 导入详情。
    pub import: LegacyImport,
}

/// 存档是否还是旧布局（`world.txt` 不是代文件桩）。读不到 `world.txt` 返回错误。
pub fn needs_layout_upgrade(dir: &Path) -> Result<bool, MigrateError> {
    let text = std::fs::read_to_string(dir.join("world.txt")).map_err(mw_save::SaveError::from)?;
    Ok(text != GENERATIONAL_STUB)
}

/// 升级布局。旧布局先用 `stamp` 创建备份（保留最近 `keep_backups` 份），再导入。
/// 已是代文件布局时不做备份，只清理导入遗留的旧文件。
pub fn upgrade_layout(
    dir: &Path,
    stamp: u64,
    keep_backups: usize,
) -> Result<LayoutReport, MigrateError> {
    let backup = if needs_layout_upgrade(dir)? {
        Some(mw_save::backup::create_backup(dir, stamp, keep_backups)?)
    } else {
        None
    };
    let import = import_legacy(dir)?;
    Ok(LayoutReport { backup, import })
}
