//! 无窗口运行器世界管理子命令集成测试。

use mw_save::backup::{list_backups, scan_corrupt, BACKUPS_DIR};
use mw_save::manage::RECORD_DISPLAY_NAME;
use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mw-headless")
}

fn run(args: &[&str]) -> Output {
    Command::new(bin()).args(args).output().unwrap()
}

fn run_ok(args: &[&str]) -> String {
    let out = run(args);
    assert!(
        out.status.success(),
        "命令失败：{}\nstderr: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn temp_root(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mw-wcli-{tag}-{}-{nanos}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn seed_world(root: &Path, slug: &str, seed: i64, name: Option<&str>) -> PathBuf {
    let dir = root.join(slug);
    let mut meta = WorldMeta {
        seed,
        spawn: Some([0, 64, 0]),
        ..WorldMeta::default()
    };
    if let Some(n) = name {
        meta.records
            .insert(RECORD_DISPLAY_NAME.to_owned(), n.to_owned());
    }
    let _store = DirStore::create_legacy(&dir, &Registry::new(), meta).unwrap();
    dir
}

#[test]
fn world_list_surfaces_corrupt_and_meta_corrupt() {
    let root = temp_root("list");
    seed_world(&root, "alpha", 7, Some("晨曦谷"));
    let beta = seed_world(&root, "beta", 9, None);
    fs::write(beta.join("r.0.0.0.corrupt"), b"bad").unwrap();
    let gamma = root.join("gamma");
    fs::create_dir_all(&gamma).unwrap();
    fs::write(gamma.join("world.txt"), b"invalid").unwrap();

    let out = run_ok(&["--world-list", root.to_str().unwrap()]);
    let lines: Vec<_> = out.lines().collect();
    assert_eq!(lines.len(), 3, "输出：{out}");
    assert!(lines[0].contains("slug=alpha") && lines[0].contains("health=ok"));
    assert!(lines[0].ends_with("name=晨曦谷"));
    assert!(
        lines[1].contains("slug=beta")
            && lines[1].contains("health=has_corrupt")
            && lines[1].contains("corrupt=1")
            && lines[1].contains("r.0.0.0.corrupt")
    );
    assert!(lines[2].contains("slug=gamma") && lines[2].contains("health=meta_corrupt"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn world_backup_prunes_and_restore_creates_pre_restore_snapshot() {
    let root = temp_root("backup");
    let dir = seed_world(&root, "home", 12, Some("基地"));
    let dir_s = dir.to_str().unwrap();

    fs::write(dir.join("r.0.0.0.mwr"), b"v1").unwrap();
    let b1 = run_ok(&["--world-backup", dir_s, "--keep", "2"]);
    let b1_name = b1.trim().strip_prefix("backup=").unwrap().to_owned();

    fs::write(dir.join("r.0.0.0.mwr"), b"v2").unwrap();
    let b2 = run_ok(&["--world-backup", dir_s, "--keep", "2"]);
    let b2_name = b2.trim().strip_prefix("backup=").unwrap().to_owned();

    fs::write(dir.join("r.0.0.0.mwr"), b"v3").unwrap();
    let b3 = run_ok(&["--world-backup", dir_s, "--keep", "2"]);
    let b3_name = b3.trim().strip_prefix("backup=").unwrap().to_owned();

    let kept = list_backups(&dir).unwrap();
    assert_eq!(kept, vec![b2_name.clone(), b3_name]);
    assert!(!dir.join(BACKUPS_DIR).join(&b1_name).exists());

    // 模拟损坏后从 b2 恢复，应清理 .corrupt 并生成 pre-restore 快照。
    fs::write(dir.join("r.0.0.0.mwr"), b"drifted").unwrap();
    fs::write(dir.join("r.1.0.0.corrupt"), b"bad").unwrap();
    let restored = run_ok(&["--world-restore", dir_s, &b2_name]);
    assert!(restored.contains(&format!("restored={b2_name}")));
    let pre = restored
        .trim()
        .split("pre_restore=")
        .nth(1)
        .unwrap()
        .to_owned();
    assert!(pre.starts_with("pre-restore."));
    assert!(scan_corrupt(&dir).unwrap().is_empty());
    assert_eq!(fs::read(dir.join("r.0.0.0.mwr")).unwrap(), b"v2");
    assert!(dir
        .join(BACKUPS_DIR)
        .join(&pre)
        .join("r.1.0.0.corrupt")
        .is_file());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn world_copy_rename_and_delete_guards() {
    let root = temp_root("manage");
    let root_s = root.to_str().unwrap();
    let src = seed_world(&root, "alpha", 5, Some("原名"));
    fs::write(src.join("r.0.0.0.mwr"), b"data").unwrap();
    run_ok(&["--world-backup", src.to_str().unwrap()]);

    let copied = run_ok(&["--world-copy", root_s, "alpha", "beta"]);
    assert!(copied.contains("copied=alpha to=beta"));
    assert!(root.join("beta/r.0.0.0.mwr").is_file());
    assert!(!root.join("beta").join(BACKUPS_DIR).exists());

    let renamed = run_ok(&["--world-rename", root_s, "beta", "gamma", "新名"]);
    assert!(renamed.contains("renamed=beta to=gamma name=新名"));
    assert!(!root.join("beta").exists());
    let listed = run_ok(&["--world-list", root_s]);
    assert!(listed
        .lines()
        .any(|l| l.contains("slug=gamma") && l.ends_with("name=新名")));

    // 删除必须提供 --confirm 且标识一致。
    assert!(!run(&["--world-delete", root_s, "gamma"]).status.success());
    assert!(
        !run(&["--world-delete", root_s, "gamma", "--confirm", "wrong"])
            .status
            .success()
    );
    assert!(root.join("gamma").is_dir());

    let deleted = run_ok(&["--world-delete", root_s, "gamma", "--confirm", "gamma"]);
    assert!(deleted.contains("deleted=gamma"));
    assert!(!root.join("gamma").exists());

    let _ = fs::remove_dir_all(&root);
}
