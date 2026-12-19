use mw_save::backup::{create_backup, list_backups, restore_backup, scan_corrupt, BACKUPS_DIR};
use mw_save::manage::{
    copy_world, delete_world, list_worlds, rename_world, WorldHealth, RECORD_DISPLAY_NAME,
};
use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::fs;
use std::path::{Path, PathBuf};

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-wmgmt-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn seed_world(root: &Path, slug: &str, seed: i64, display_name: Option<&str>) -> PathBuf {
    let dir = root.join(slug);
    let mut meta = WorldMeta {
        seed,
        spawn: Some([1, 64, -2]),
        ..WorldMeta::default()
    };
    if let Some(name) = display_name {
        meta.records
            .insert(RECORD_DISPLAY_NAME.to_owned(), name.to_owned());
    }
    let _store = DirStore::create_legacy(&dir, &Registry::new(), meta).unwrap();
    dir
}

#[test]
fn list_worlds_skips_empty_and_surfaces_corrupt_health() {
    let root = temp_root("list");
    assert!(list_worlds(&root.join("missing")).unwrap().is_empty());

    let ok_dir = seed_world(&root, "alpha", 7, Some("晨曦谷"));
    create_backup(&ok_dir, 100, 0).unwrap();

    let corrupt_dir = seed_world(&root, "beta", 9, None);
    fs::write(corrupt_dir.join("r.0.0.0.corrupt"), b"bad").unwrap();
    fs::write(corrupt_dir.join("state.tags.corrupt"), b"bad").unwrap();

    let meta_bad = root.join("gamma");
    fs::create_dir_all(&meta_bad).unwrap();
    fs::write(meta_bad.join("world.txt"), b"not a valid header").unwrap();

    let meta_missing = root.join("delta");
    fs::create_dir_all(&meta_missing).unwrap();
    fs::write(meta_missing.join("r.1.0.0.corrupt"), b"bad").unwrap();

    fs::create_dir_all(root.join("empty-dir")).unwrap();
    fs::create_dir_all(root.join(".tmp-staging")).unwrap();
    fs::write(root.join("notes.txt"), b"ignore").unwrap();

    let worlds = list_worlds(&root).unwrap();
    let slugs: Vec<_> = worlds.iter().map(|w| w.slug.as_str()).collect();
    assert_eq!(slugs, vec!["alpha", "beta", "delta", "gamma"]);

    assert_eq!(worlds[0].display_name, "晨曦谷");
    assert_eq!(worlds[0].seed, Some(7));
    assert_eq!(worlds[0].spawn, Some([1, 64, -2]));
    assert_eq!(worlds[0].health, WorldHealth::Ok);
    assert_eq!(worlds[0].backup_count, 1);

    assert_eq!(worlds[1].display_name, "beta");
    assert_eq!(
        worlds[1].health,
        WorldHealth::HasCorrupt(vec!["r.0.0.0.corrupt".into(), "state.tags.corrupt".into()])
    );

    assert_eq!(worlds[2].seed, None);
    assert!(matches!(worlds[2].health, WorldHealth::MetaCorrupt(_)));

    assert_eq!(worlds[3].seed, None);
    assert!(matches!(worlds[3].health, WorldHealth::MetaCorrupt(_)));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rename_copy_and_delete_world_paths_and_guards() {
    let root = temp_root("ops");
    let src = seed_world(&root, "home", 42, Some("主世界"));
    fs::write(src.join("r.0.0.0.mwr"), b"region-v1").unwrap();
    fs::write(src.join("world.tmp999"), b"ignore-tmp").unwrap();
    create_backup(&src, 5, 0).unwrap();

    rename_world(&root, "home", "home", Some("主世界·改")).unwrap();
    let after_name = list_worlds(&root).unwrap();
    assert_eq!(after_name[0].slug, "home");
    assert_eq!(after_name[0].display_name, "主世界·改");

    copy_world(&root, "home", "clone", Some("副本")).unwrap();
    assert!(root.join("clone/r.0.0.0.mwr").is_file());
    assert!(!root.join("clone/world.tmp999").exists());
    assert!(!root.join("clone").join(BACKUPS_DIR).exists());
    assert!(copy_world(&root, "home", "clone", None).is_err());
    assert!(copy_world(&root, "home", "home", None).is_err());

    rename_world(&root, "clone", "archive", Some("归档")).unwrap();
    assert!(!root.join("clone").exists());
    assert!(root.join("archive/world.txt").is_file());
    assert!(rename_world(&root, "archive", "home", None).is_err());
    assert!(rename_world(&root, "home", "home-bad", Some("   ")).is_err());
    assert!(root.join("home").is_dir());

    let non_save = root.join("misc");
    fs::create_dir_all(&non_save).unwrap();
    fs::write(non_save.join("readme.txt"), b"keep").unwrap();
    assert!(delete_world(&root, "misc", "misc").is_err());
    assert!(non_save.is_dir());

    assert!(delete_world(&root, "archive", "wrong").is_err());
    assert!(root.join("archive").is_dir());
    delete_world(&root, "archive", "archive").unwrap();
    assert!(!root.join("archive").exists());

    for bad in ["", ".", "..", ".hidden", "a/b", "a\\b", "bad\nname"] {
        assert!(rename_world(&root, "home", bad, None).is_err(), "{bad:?}");
        assert!(copy_world(&root, "home", bad, None).is_err(), "{bad:?}");
        assert!(delete_world(&root, bad, bad).is_err(), "{bad:?}");
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn backups_order_numerically_prune_and_skip_temps() {
    let root = temp_root("backups");
    let missing = root.join("no-meta");
    fs::create_dir_all(&missing).unwrap();
    assert!(create_backup(&missing, 1, 2).is_err());

    let dir = seed_world(&root, "world", 11, None);
    assert!(list_backups(&dir).unwrap().is_empty());
    fs::write(dir.join(".tmp-drop"), b"skip").unwrap();
    fs::write(dir.join("player-1.tmp"), b"skip").unwrap();
    fs::write(dir.join("r.0.0.0.mwr"), b"v1").unwrap();

    assert_eq!(create_backup(&dir, 9, 2).unwrap(), "b.9");
    assert!(create_backup(&dir, 9, 2).is_err());
    assert_eq!(create_backup(&dir, 10, 2).unwrap(), "b.10");
    assert_eq!(create_backup(&dir, 2, 2).unwrap(), "b.2");

    // 应按数值顺序保留 9 与 10，裁掉 2；手动放入的临时目录应被忽略。
    fs::create_dir_all(dir.join(BACKUPS_DIR).join("b.99.tmp")).unwrap();
    assert_eq!(list_backups(&dir).unwrap(), vec!["b.9", "b.10"]);
    assert!(!dir.join(BACKUPS_DIR).join("b.9/player-1.tmp").exists());
    assert!(!dir.join(BACKUPS_DIR).join("b.9/.tmp-drop").exists());
    assert_eq!(
        fs::read(dir.join(BACKUPS_DIR).join("b.9/r.0.0.0.mwr")).unwrap(),
        b"v1"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn restore_creates_pre_restore_snapshot_and_clears_corrupt_markers() {
    let root = temp_root("restore");
    let dir = seed_world(&root, "world", 33, Some("稳定档"));
    fs::write(dir.join("r.0.0.0.mwr"), b"good-region").unwrap();
    fs::write(dir.join("state.machines.mws"), b"good-state").unwrap();
    let backup = create_backup(&dir, 100, 1).unwrap();

    // 模拟损坏与额外实时文件。
    fs::remove_file(dir.join("r.0.0.0.mwr")).unwrap();
    fs::write(dir.join("r.0.0.0.corrupt"), b"bad-region").unwrap();
    fs::write(dir.join("state.machines.mws"), b"drifted-state").unwrap();
    fs::write(dir.join("extra.mwr"), b"stale").unwrap();
    assert_eq!(scan_corrupt(&dir).unwrap(), vec!["r.0.0.0.corrupt"]);

    // 拒绝非法备份名与路径穿越。
    for bad in ["../world", "b.100/..", "b.abc", "other.100", "b."] {
        assert!(restore_backup(&dir, bad, 200).is_err(), "{bad:?}");
    }
    assert!(restore_backup(&dir, "b.999", 200).is_err());

    let pre = restore_backup(&dir, &backup, 200).unwrap();
    assert_eq!(pre, "pre-restore.200");
    assert!(scan_corrupt(&dir).unwrap().is_empty());
    assert_eq!(fs::read(dir.join("r.0.0.0.mwr")).unwrap(), b"good-region");
    assert_eq!(
        fs::read(dir.join("state.machines.mws")).unwrap(),
        b"good-state"
    );
    assert!(!dir.join("extra.mwr").exists());

    // 恢复前快照必须保留原损坏标记与漂移状态，且不会被 b.* 裁剪删除。
    let pre_dir = dir.join(BACKUPS_DIR).join(&pre);
    assert!(pre_dir.join("r.0.0.0.corrupt").is_file());
    assert_eq!(
        fs::read(pre_dir.join("state.machines.mws")).unwrap(),
        b"drifted-state"
    );
    assert!(restore_backup(&dir, &backup, 200).is_err());

    create_backup(&dir, 300, 1).unwrap();
    assert_eq!(
        list_backups(&dir).unwrap(),
        vec!["pre-restore.200", "b.300"]
    );

    let _ = fs::remove_dir_all(&root);
}
