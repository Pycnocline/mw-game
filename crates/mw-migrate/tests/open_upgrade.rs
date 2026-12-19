//! `open_or_upgrade` 与 `SaveLock` 端到端集成测试。

use mw_migrate::{
    builtin, current_targets, open_or_upgrade, OpenError, Options, Outcome, Refusal, RenameBlocks,
    SaveLock, LOCK_FILE,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta, Writer};
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mw-open-upgrade-{tag}-{}-{}",
            std::process::id(),
            id
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn seed_save(dir: &Path, reg: &Registry, stone: mw_world::BlockId) {
    let mut store = DirStore::create_legacy(
        dir,
        reg,
        WorldMeta {
            seed: 2026,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    store.put(ChunkPos::new(-1, 0, 1), &Chunk::filled(stone));
    store.flush().unwrap();
    let mut w = Writer::new();
    w.u8(1).u32(11);
    store.write_state("machines", &w.finish()).unwrap();
}

#[test]
fn concurrent_open_is_rejected_and_lock_releases_on_drop() {
    let dir = TempDir::new("lock");
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    seed_save(&dir.0, &reg, stone);

    let opened = open_or_upgrade(
        &dir.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |_| Ok(()),
    )
    .unwrap();
    assert!(opened.upgrade.is_none());
    assert!(dir.0.join(LOCK_FILE).exists());

    let second = open_or_upgrade(
        &dir.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |_| Ok(()),
    );
    assert!(matches!(second, Err(OpenError::Locked(_))));
    assert!(matches!(
        SaveLock::acquire(&dir.0),
        Err(OpenError::Locked(_))
    ));

    drop(opened);
    assert!(!dir.0.join(LOCK_FILE).exists());

    let reopened = open_or_upgrade(
        &dir.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |_| Ok(()),
    )
    .unwrap();
    assert!(dir.0.join(LOCK_FILE).exists());
    drop(reopened);
    assert!(!dir.0.join(LOCK_FILE).exists());
}

#[test]
fn future_version_and_invalid_meta_are_refused_without_mutation() {
    let future = TempDir::new("future");
    let future_text = "mw-world-save 99\nseed 7\nnames 1\nbase:air\n";
    fs::write(future.0.join("world.txt"), future_text).unwrap();
    let reg = Registry::new();

    let err = open_or_upgrade(
        &future.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |_| Ok(()),
    );
    assert!(matches!(
        err,
        Err(OpenError::Refused(Refusal::TooNew {
            found: 99,
            supported: 1,
            ..
        }))
    ));
    assert_eq!(
        fs::read_to_string(future.0.join("world.txt")).unwrap(),
        future_text
    );
    assert!(!future.0.join(LOCK_FILE).exists());

    let bad_pin = TempDir::new("bad-pin");
    let mut store = DirStore::create_legacy(
        &bad_pin.0,
        &reg,
        WorldMeta {
            seed: 5,
            records: [("generator.version".into(), "42".into())].into(),
            ..WorldMeta::default()
        },
    )
    .unwrap();
    store.flush().unwrap();
    drop(store);
    let before = fs::read_to_string(bad_pin.0.join("world.txt")).unwrap();

    let err = open_or_upgrade(
        &bad_pin.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |meta| {
            if meta.records.get("generator.version").map(String::as_str) == Some("42") {
                return Err("unsupported generator version 42".into());
            }
            Ok(())
        },
    );
    assert!(matches!(err, Err(OpenError::InvalidMeta(_))));
    assert_eq!(
        fs::read_to_string(bad_pin.0.join("world.txt")).unwrap(),
        before
    );
    assert!(!bad_pin.0.join(LOCK_FILE).exists());
}

#[test]
fn legacy_fixture_auto_upgrades_creates_clean_backup_and_skips_lockfile() {
    let dir = TempDir::new("upgrade");
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    seed_save(&dir.0, &reg, stone);

    let mut migrations = builtin();
    migrations
        .add(Box::new(RenameBlocks {
            from: 1,
            renames: vec![("base:stone".into(), "base:rock".into())],
        }))
        .unwrap();
    let mut targets = current_targets();
    targets.meta = 2;

    let dummy = TempDir::new("dummy");
    let opened = open_or_upgrade(
        &dir.0,
        &migrations,
        &targets,
        &Options::default(),
        |_| DirStore::create_legacy(&dummy.0, &reg, WorldMeta::default()),
        |_| Ok(()),
    );
    // 使用临时空目录验证升级后的磁盘文件；释放锁后锁文件被清理，备份目录不含锁文件。
    assert!(opened.is_ok());
    drop(opened);
    let upgraded_text = fs::read_to_string(dir.0.join("world.txt")).unwrap();
    assert!(upgraded_text.starts_with("mw-world-save 2\n"));
    assert!(upgraded_text.contains("base:rock"));
    assert!(dir.0.join("backup.v1.0000/world.txt").exists());
    assert!(
        !dir.0.join("backup.v1.0000").join(LOCK_FILE).exists(),
        "锁文件不得写入备份目录"
    );
    assert!(!dir.0.join(LOCK_FILE).exists());
}

#[test]
fn pending_journal_is_recovered_and_reports_upgrade_failed() {
    let dir = TempDir::new("journal");
    let reg = Registry::new();
    let store = DirStore::create_legacy(
        &dir.0,
        &reg,
        WorldMeta {
            seed: 12,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    drop(store);
    fs::write(
        dir.0.join("migrate.journal"),
        b"backup.v1.0001\nworld.txt\nprepare\n",
    )
    .unwrap();

    let err = open_or_upgrade(
        &dir.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &reg),
        |_| Ok(()),
    );
    match err {
        Err(OpenError::UpgradeFailed(report)) => {
            assert!(!report.recovery_required);
            assert!(matches!(report.outcome, Outcome::RolledBack(_)));
        }
        Ok(_) => panic!("expected interrupted journal recovery report"),
        Err(other) => panic!("unexpected error: {other}"),
    }
    assert!(!dir.0.join("migrate.journal").exists());
    assert!(!dir.0.join(LOCK_FILE).exists());
}
