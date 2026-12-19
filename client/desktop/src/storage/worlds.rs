//! 世界存档管理、健康摘要与备份时间戳辅助函数（宿主层）。

use std::path::{Path, PathBuf};

/// 当前 Unix 时间戳（秒）。
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 返回不与已有备份目录冲突的时间戳（以当前 Unix 秒为起点）。
pub fn unique_backup_stamp(dir: &Path, prefix: &str) -> u64 {
    let mut stamp = unix_now();
    let backups = dir.join(mw_save::backup::BACKUPS_DIR);
    while backups.join(format!("{prefix}.{stamp}")).exists() {
        stamp = stamp.saturating_add(1);
    }
    stamp
}

/// 返回 `(所属根目录, 存档目录)`，兼容旧版单一存档 `voxel-world`。
pub fn world_location(slug: &str) -> Result<(PathBuf, PathBuf), String> {
    if slug.is_empty()
        || slug == "."
        || slug == ".."
        || slug.starts_with('.')
        || slug.contains(['/', '\\'])
    {
        return Err(mw_ui::i18n::tr("desk.worlds.bad_slug"));
    }
    let root = super::directory()?;
    let worlds_root = root.join("worlds");
    let parent = if worlds_root.join(slug).exists() {
        worlds_root
    } else if slug == "voxel-world" || slug.starts_with("voxel-world-copy") {
        root
    } else {
        worlds_root
    };
    let dir = parent.join(slug);
    Ok((parent, dir))
}

fn to_world_entry(parent: &Path, s: mw_save::manage::WorldSummary) -> mw_ui::WorldEntry {
    let health = match s.health {
        mw_save::manage::WorldHealth::Ok => mw_ui::WorldHealthBadge::Healthy,
        mw_save::manage::WorldHealth::HasCorrupt(files) => {
            mw_ui::WorldHealthBadge::HasCorrupt(files.len())
        }
        mw_save::manage::WorldHealth::MetaCorrupt(_) => mw_ui::WorldHealthBadge::MetaCorrupt,
    };
    let backups = mw_save::backup::list_backups(&parent.join(&s.slug)).unwrap_or_default();
    let backup_count = backups.len();
    mw_ui::WorldEntry {
        slug: s.slug,
        display_name: s.display_name,
        seed: s.seed,
        health,
        backup_count,
        backups,
    }
}

/// 列出标题界面世界管理所需的存档条目（含健康状态与备份），兼容旧版 `voxel-world`。
pub fn world_entries() -> Vec<mw_ui::WorldEntry> {
    if std::env::var_os("MW_NO_SAVE").is_some() {
        return Vec::new();
    }
    let Ok(root) = super::directory() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let worlds_root = root.join("worlds");
    if let Ok(list) = mw_save::manage::list_worlds(&worlds_root) {
        out.extend(list.into_iter().map(|s| to_world_entry(&worlds_root, s)));
    }
    if let Ok(list) = mw_save::manage::list_worlds(&root) {
        out.extend(
            list.into_iter()
                .filter(|s| s.slug == "voxel-world" || s.slug.starts_with("voxel-world-copy"))
                .map(|s| to_world_entry(&root, s)),
        );
    }
    out
}

/// 复制指定世界到新的唯一标识，返回新世界标识。
pub fn copy_world_slug(slug: &str) -> Result<String, String> {
    let (parent, _) = world_location(slug)?;
    let base = format!("{slug}-copy");
    let dst = if !parent.join(&base).exists() {
        base
    } else {
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|name| !parent.join(name).exists())
            .ok_or_else(|| mw_ui::i18n::tr("desk.worlds.copy_dir_failed"))?
    };
    mw_save::manage::copy_world(&parent, slug, &dst, None).map_err(|e| {
        mw_ui::i18n::tr_args("desk.worlds.copy_failed", &[("error", &e.to_string())])
    })?;
    Ok(dst)
}
