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

fn world_slug(dir: &Path) -> String {
    dir.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_owned()
}

fn check_continue_world(dir: &Path) -> Result<(), String> {
    let _ = std::fs::read_to_string(dir.join("world.txt"))
        .map_err(|e| mw_ui::i18n::tr_args("desk.worlds.read_err", &[("error", &e.to_string())]))?;
    let meta = mw_save::read_world_meta(dir).map_err(|e| {
        mw_ui::i18n::tr_args("desk.worlds.meta_corrupt", &[("error", &e.to_string())])
    })?;
    if meta.spawn.is_none() {
        return Err(mw_ui::i18n::tr("desk.worlds.missing_spawn"));
    }
    if !meta.records.contains_key("overrides") {
        return Err(mw_ui::i18n::tr("desk.worlds.missing_overrides"));
    }
    Ok(())
}

/// 校验指定世界目录是否可安全打开；失败时返回原因，绝不回落到其他存档。
fn check_selected_world(dir: &Path) -> Result<PathBuf, String> {
    check_continue_world(dir)?;
    Ok(dir.to_path_buf())
}

/// 解析并校验选中的世界标识，通过时返回该世界目录，失败时返回可读原因且不回落。
pub fn selected_world_dir(slug: &str) -> Result<PathBuf, String> {
    let (_, dir) = world_location(slug)?;
    check_selected_world(&dir)
}

/// 按最近游玩顺序检查候选世界元数据健康度，返回 `(可尝试路径, 已跳过 (slug, 原因))`。
pub fn classify_continue_worlds(
    worlds: Vec<super::SavedWorld>,
) -> (Vec<PathBuf>, Vec<(String, String)>) {
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();
    for w in worlds {
        match check_continue_world(&w.dir) {
            Ok(()) => candidates.push(w.dir),
            Err(reason) => skipped.push((world_slug(&w.dir), reason)),
        }
    }
    (candidates, skipped)
}

/// 预过滤“继续游戏”候选列表，记录损坏世界的 `(slug, 原因)`。
pub fn continue_candidates() -> (Vec<PathBuf>, Vec<(String, String)>) {
    classify_continue_worlds(super::saved_worlds())
}

/// 将被跳过的损坏存档列表格式化为用户可见提示。
pub fn format_skipped_notice(skipped: &[(String, String)]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let sep = mw_ui::i18n::tr("desk.worlds.skipped_sep");
    let list = skipped
        .iter()
        .map(|(slug, reason)| {
            mw_ui::i18n::tr_args(
                "desk.worlds.skipped_item",
                &[("slug", slug), ("reason", reason)],
            )
        })
        .collect::<Vec<_>>()
        .join(&sep);
    Some(mw_ui::i18n::tr_args(
        "desk.worlds.skipped_corrupt",
        &[("list", &list)],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn make_world(root: &Path, slug: &str, text: &str, age_secs: u64) -> super::super::SavedWorld {
        let dir = root.join(slug);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("world.txt"), text).unwrap();
        super::super::SavedWorld {
            dir,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(age_secs),
        }
    }

    #[test]
    fn continue_candidates_skips_corrupt_newest_and_falls_back_to_valid_world() {
        let root = std::env::temp_dir().join(format!("mw-continue-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let newest_bad = make_world(&root, "newest-corrupt", "not-a-valid-save\n", 300);
        let missing_spawn = make_world(
            &root,
            "missing-spawn",
            "mw-world-save 1\nseed 7\nrecord overrides ok\nnames 1\nbase:air\n",
            250,
        );
        let missing_overrides = make_world(
            &root,
            "missing-overrides",
            "mw-world-save 1\nseed 7\nspawn 0 64 0\nnames 1\nbase:air\n",
            200,
        );
        let valid_older = make_world(
            &root,
            "valid-older",
            "mw-world-save 1\nseed 42\nspawn 0 64 0\nrecord overrides \nnames 1\nbase:air\n",
            100,
        );
        let valid_dir = valid_older.dir.clone();

        let (candidates, skipped) = classify_continue_worlds(vec![
            newest_bad,
            missing_spawn,
            missing_overrides,
            valid_older,
        ]);
        assert_eq!(candidates, vec![valid_dir]);
        assert_eq!(skipped.len(), 3);
        assert_eq!(skipped[0].0, "newest-corrupt");
        assert_eq!(skipped[1].0, "missing-spawn");
        assert_eq!(skipped[2].0, "missing-overrides");
        let notice = format_skipped_notice(&skipped).expect("should report skipped saves");
        assert!(notice.contains("newest-corrupt"));
        assert!(notice.contains("missing-spawn"));
        assert!(notice.contains("missing-overrides"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn selected_world_opens_exact_save_and_never_falls_back_on_corrupt() {
        let root = std::env::temp_dir().join(format!("mw-selected-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let valid_meta =
            "mw-world-save 1\nseed 42\nspawn 0 64 0\nrecord overrides \nnames 1\nbase:air\n";
        let first = make_world(&root, "alpha", valid_meta, 100);
        let second = make_world(&root, "beta", valid_meta, 200);
        let corrupt = make_world(&root, "bad", "not-a-valid-save\n", 300);

        assert_eq!(check_selected_world(&first.dir), Ok(first.dir.clone()));
        assert_eq!(check_selected_world(&second.dir), Ok(second.dir.clone()));
        let err = check_selected_world(&corrupt.dir).expect_err("corrupt world must fail");
        assert!(err.contains("元数据损坏"), "unexpected error: {err}");
        let missing = root.join("missing");
        let missing_err = check_selected_world(&missing).expect_err("missing world must fail");
        assert!(
            missing_err.contains("无法读取 world.txt"),
            "unexpected error: {missing_err}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn check_continue_world_accepts_generational_save() {
        let dir = std::env::temp_dir().join(format!("mw-desk-gen-continue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut meta = mw_save::WorldMeta {
            seed: 9,
            spawn: Some([0, 64, 0]),
            ..Default::default()
        };
        meta.records.insert("overrides".into(), String::new());
        let _ =
            mw_save::DirStore::create_generational(&dir, &mw_world::Registry::new(), meta).unwrap();
        assert_eq!(check_continue_world(&dir), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
