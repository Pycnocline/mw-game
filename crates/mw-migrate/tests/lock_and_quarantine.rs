//! 陈旧锁恢复与重复坏档隔离（唯一备份/隔离文件名）集成测试。

use mw_migrate::{
    builtin, current_targets, migrate, MemFs, OpenError, Options, Outcome, SaveFs, SaveLock,
    LOCK_FILE,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mw-lock-quarantine-{tag}-{}-{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn dead_pid() -> u32 {
    let mut child = std::process::Command::new("sh")
        .args(["-c", "exit 0"])
        .spawn()
        .expect("spawn short-lived child");
    let pid = child.id();
    let _ = child.wait();
    pid
}

#[test]
fn stale_lock_from_dead_pid_is_recovered_on_acquire() {
    let dir = TempDir::new("dead-pid");
    let lock_path = dir.0.join(LOCK_FILE);
    #[cfg(unix)]
    let stale_pid = dead_pid();
    #[cfg(not(unix))]
    let stale_pid = 999_999u32;
    fs::write(&lock_path, format!("pid={stale_pid}\n")).unwrap();

    let lock = SaveLock::acquire(&dir.0).expect("stale lock from dead pid should be recovered");
    let written = fs::read_to_string(&lock_path).unwrap();
    assert_eq!(written, format!("pid={}\n", std::process::id()));
    drop(lock);
    assert!(!lock_path.exists());
}

#[test]
fn active_lock_from_current_pid_still_returns_locked() {
    let dir = TempDir::new("active-pid");
    let lock_path = dir.0.join(LOCK_FILE);
    fs::write(&lock_path, format!("pid={}\n", std::process::id())).unwrap();

    let err = SaveLock::acquire(&dir.0);
    assert!(matches!(err, Err(OpenError::Locked(_))));
    assert!(lock_path.exists());
}

#[test]
fn repeated_corrupt_state_quarantine_succeeds_with_unique_backup_and_corrupt_name() {
    let mut fs = MemFs::new();
    let meta = b"mw-world-save 1\nseed 42\nnames 2\nbase:air\nbase:stone\n";
    fs.files.insert("world.txt".into(), meta.to_vec());
    let bad1 = b"MWSTbad-checksum-1".to_vec();
    let bad2 = b"MWSTbad-checksum-2".to_vec();
    let bad3 = b"MWSTbad-checksum-3".to_vec();
    let targets = current_targets();
    let opts = Options {
        stamp: 1_700_000_000,
        keep_backups: 5,
        ..Options::default()
    };

    fs.files.insert("state.machines.mws".into(), bad1.clone());
    let r1 = migrate(&mut fs, &builtin(), &targets, &opts);
    assert_eq!(r1.outcome, Outcome::Migrated);
    assert_eq!(r1.backup.as_deref(), Some("backup.v1.1700000000"));
    assert_eq!(r1.quarantined, ["state.machines.mws.corrupt"]);

    fs.files.insert("state.machines.mws".into(), bad2.clone());
    let r2 = migrate(&mut fs, &builtin(), &targets, &opts);
    assert_eq!(r2.outcome, Outcome::Migrated);
    assert_eq!(r2.backup.as_deref(), Some("backup.v1.1700000000-1"));
    assert_eq!(r2.quarantined, ["state.machines.mws.1700000000.corrupt"]);

    fs.files.insert("state.machines.mws".into(), bad3.clone());
    let r3 = migrate(&mut fs, &builtin(), &targets, &opts);
    assert_eq!(r3.outcome, Outcome::Migrated);
    assert_eq!(r3.backup.as_deref(), Some("backup.v1.1700000000-2"));
    assert_eq!(r3.quarantined, ["state.machines.mws.1700000000-1.corrupt"]);

    assert_eq!(fs.read("state.machines.mws.corrupt").unwrap(), bad1);
    assert_eq!(
        fs.read("state.machines.mws.1700000000.corrupt").unwrap(),
        bad2
    );
    assert_eq!(
        fs.read("state.machines.mws.1700000000-1.corrupt").unwrap(),
        bad3
    );
    assert!(fs.read("state.machines.mws").is_err());
}
