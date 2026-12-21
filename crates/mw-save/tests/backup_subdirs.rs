//! 备份、恢复和复制世界都带上状态子目录。

use mw_save::backup::{create_backup, restore_backup};
use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::fs;

#[test]
fn state_subdirectories_travel_with_backups() {
    let dir = std::env::temp_dir().join(format!("mw-backup-subdirs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    DirStore::create(&dir, &Registry::new(), WorldMeta::default()).unwrap();
    for sub in ["players", "journal"] {
        fs::create_dir(dir.join(sub)).unwrap();
        fs::write(dir.join(sub).join("one"), b"old").unwrap();
    }

    let name = create_backup(&dir, 1, 0).unwrap();
    fs::write(dir.join("players/one"), b"new").unwrap();
    fs::write(dir.join("journal/two"), b"later").unwrap();
    restore_backup(&dir, &name, 2).unwrap();

    assert_eq!(fs::read(dir.join("players/one")).unwrap(), b"old");
    assert!(!dir.join("journal/two").exists(), "备份之后的日志段要撤掉");
    let pre = dir.join("backups/pre-restore.2");
    assert_eq!(fs::read(pre.join("players/one")).unwrap(), b"new");
    fs::remove_dir_all(dir).unwrap();
}
