//! 命令行世界管理子命令：直接复用 `mw_save::manage` 与 `mw_save::backup`。

use mw_save::backup::{create_backup, restore_backup, BACKUPS_DIR};
use mw_save::manage::{copy_world, delete_world, list_worlds, rename_world, WorldHealth};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_KEEP_BACKUPS: usize = 5;

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn unique_stamp(world_dir: &Path, prefix: &str) -> u64 {
    let mut stamp = unix_now();
    let backups = world_dir.join(BACKUPS_DIR);
    while backups.join(format!("{prefix}.{stamp}")).exists() {
        stamp = stamp.saturating_add(1);
    }
    stamp
}

fn next_str(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("{flag} 缺少参数"))
}

fn expect_end(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<(), String> {
    match args.next() {
        None => Ok(()),
        Some(extra) => Err(format!("{flag} 多余参数：{extra}")),
    }
}

/// 若首参数属于世界管理子命令则执行并返回结果，否则返回 `None`。
pub(crate) fn try_run() -> Option<Result<(), String>> {
    let raw: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| "无效的参数编码".to_owned()))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(v) => v,
        Err(_) => return None,
    };
    let first = raw.first()?.as_str();
    let is_world_cmd = matches!(
        first,
        "--world-list"
            | "--world-backup"
            | "--world-restore"
            | "--world-copy"
            | "--world-rename"
            | "--world-delete"
    );
    if !is_world_cmd {
        return None;
    }
    let mut iter = raw.into_iter();
    let cmd = iter.next()?;
    Some(dispatch(&cmd, &mut iter))
}

fn dispatch(cmd: &str, args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    match cmd {
        "--world-list" => cmd_list(args),
        "--world-backup" => cmd_backup(args),
        "--world-restore" => cmd_restore(args),
        "--world-copy" => cmd_copy(args),
        "--world-rename" => cmd_rename(args),
        "--world-delete" => cmd_delete(args),
        _ => Err(format!("未知世界管理命令：{cmd}")),
    }
}

fn cmd_list(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let root = next_str(args, "--world-list")?;
    expect_end(args, "--world-list")?;
    let worlds = list_worlds(Path::new(&root)).map_err(|e| format!("列举世界失败：{e}"))?;
    for w in worlds {
        let seed = w.seed.map_or_else(|| "none".to_owned(), |s| s.to_string());
        let health = match w.health {
            WorldHealth::Ok => "health=ok".to_owned(),
            WorldHealth::HasCorrupt(files) => {
                format!(
                    "health=has_corrupt corrupt={} files={}",
                    files.len(),
                    files.join(",")
                )
            }
            WorldHealth::MetaCorrupt(_) => "health=meta_corrupt".to_owned(),
        };
        println!(
            "slug={} seed={seed} backups={} {health} name={}",
            w.slug, w.backup_count, w.display_name
        );
    }
    Ok(())
}

fn cmd_backup(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let dir = next_str(args, "--world-backup")?;
    let mut keep = DEFAULT_KEEP_BACKUPS;
    if let Some(flag) = args.next() {
        if flag != "--keep" {
            return Err(format!("--world-backup 无法识别参数：{flag}"));
        }
        let val = next_str(args, "--keep")?;
        keep = val
            .parse::<usize>()
            .map_err(|_| format!("--keep 参数错误：{val}"))?;
    }
    expect_end(args, "--world-backup")?;
    let path = Path::new(&dir);
    let stamp = unique_stamp(path, "b");
    let name = create_backup(path, stamp, keep).map_err(|e| format!("创建备份失败：{e}"))?;
    println!("backup={name}");
    Ok(())
}

fn cmd_restore(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let dir = next_str(args, "--world-restore")?;
    let backup = next_str(args, "--world-restore")?;
    expect_end(args, "--world-restore")?;
    let path = Path::new(&dir);
    let stamp = unique_stamp(path, "pre-restore");
    let pre = restore_backup(path, &backup, stamp).map_err(|e| format!("恢复备份失败：{e}"))?;
    println!("restored={backup} pre_restore={pre}");
    Ok(())
}

fn cmd_copy(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let root = next_str(args, "--world-copy")?;
    let src = next_str(args, "--world-copy")?;
    let dst = next_str(args, "--world-copy")?;
    expect_end(args, "--world-copy")?;
    copy_world(Path::new(&root), &src, &dst, None).map_err(|e| format!("复制世界失败：{e}"))?;
    println!("copied={src} to={dst}");
    Ok(())
}

fn cmd_rename(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let root = next_str(args, "--world-rename")?;
    let src = next_str(args, "--world-rename")?;
    let dst = next_str(args, "--world-rename")?;
    let name = args.next();
    expect_end(args, "--world-rename")?;
    rename_world(Path::new(&root), &src, &dst, name.as_deref())
        .map_err(|e| format!("重命名世界失败：{e}"))?;
    match name {
        Some(n) => println!("renamed={src} to={dst} name={n}"),
        None => println!("renamed={src} to={dst}"),
    }
    Ok(())
}

fn cmd_delete(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let root = next_str(args, "--world-delete")?;
    let slug = next_str(args, "--world-delete")?;
    let flag = next_str(args, "--world-delete")?;
    if flag != "--confirm" {
        return Err("删除世界必须提供 --confirm <slug>".into());
    }
    let confirm = next_str(args, "--confirm")?;
    expect_end(args, "--world-delete")?;
    delete_world(Path::new(&root), &slug, &confirm).map_err(|e| format!("删除世界失败：{e}"))?;
    println!("deleted={slug}");
    Ok(())
}
