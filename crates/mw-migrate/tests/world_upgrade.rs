//! 存档升级预判与目录级升级入口集成测试。

use mw_migrate::{
    builtin, current_targets, needs_upgrade, upgrade_dir, DirFs, MemFs, Options, Outcome, Refusal,
    RenameBlocks, SaveFs,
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
        let path =
            std::env::temp_dir().join(format!("mw-upgrade-{tag}-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn seed_world_dir(path: &Path) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create_legacy(
        path,
        &reg,
        WorldMeta {
            seed: 99,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    store.put(ChunkPos::new(-1, 0, 2), &Chunk::filled(stone));
    store.flush().unwrap();
    let mut w = Writer::new();
    w.u8(1).u32(7);
    let data = w.finish();
    store.write_state("machines", &data).unwrap();
}

#[test]
fn needs_upgrade_checks_versions_journal_and_refusals() {
    let mut fs = MemFs::new();
    let mut targets = current_targets();
    assert!(matches!(
        needs_upgrade(&fs, &targets),
        Err(Refusal::MetaCorrupt(_))
    ));

    fs.files.insert(
        "world.txt".into(),
        b"mw-world-save 1\nseed 42\nnames 2\nbase:air\nbase:stone\n".to_vec(),
    );
    assert_eq!(needs_upgrade(&fs, &targets), Ok(false));

    targets.meta = 2;
    assert_eq!(needs_upgrade(&fs, &targets), Ok(true));

    targets.meta = 1;
    fs.files.insert(
        "world.txt".into(),
        b"mw-world-save 3\nseed 42\nnames 2\nbase:air\nbase:stone\n".to_vec(),
    );
    assert!(matches!(
        needs_upgrade(&fs, &targets),
        Err(Refusal::TooNew {
            found: 3,
            supported: 1,
            ..
        })
    ));

    fs.files.insert(
        "world.txt".into(),
        b"mw-world-save 1\nseed 42\nnames 2\nbase:air\nbase:stone\n".to_vec(),
    );
    fs.files
        .insert("state.machines.mws".into(), b"corrupt".to_vec());
    assert_eq!(needs_upgrade(&fs, &targets), Ok(true));

    fs.files.remove("state.machines.mws");
    fs.files.insert(
        "migrate.journal".into(),
        b"backup.v1.0001\nworld.txt\nprepare\n".to_vec(),
    );
    assert_eq!(needs_upgrade(&fs, &targets), Ok(true));
}

#[test]
fn upgrade_dir_validates_path_noop_and_migrates() {
    let missing = std::env::temp_dir().join(format!(
        "mw-upgrade-missing-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let err = upgrade_dir(
        &missing,
        &builtin(),
        &current_targets(),
        &Options::default(),
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);

    let file_dir = TempDir::new("file");
    let file_path = file_dir.0.join("not-a-dir.txt");
    fs::write(&file_path, b"hello").unwrap();
    let err = upgrade_dir(
        &file_path,
        &builtin(),
        &current_targets(),
        &Options::default(),
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);

    let world = TempDir::new("world");
    seed_world_dir(&world.0);

    let dir_fs = DirFs::new(&world.0);
    assert_eq!(needs_upgrade(&dir_fs, &current_targets()), Ok(false));
    let noop = upgrade_dir(
        &world.0,
        &builtin(),
        &current_targets(),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(noop.outcome, Outcome::NoOp);

    let mut targets = current_targets();
    targets.meta = 2;
    assert_eq!(needs_upgrade(&dir_fs, &targets), Ok(true));

    let mut registry = builtin();
    registry
        .add(Box::new(RenameBlocks {
            from: 1,
            renames: vec![("base:stone".into(), "base:rock".into())],
        }))
        .unwrap();
    let report = upgrade_dir(&world.0, &registry, &targets, &Options::default()).unwrap();
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(needs_upgrade(&dir_fs, &targets), Ok(false));

    let meta_text = String::from_utf8(dir_fs.read("world.txt").unwrap()).unwrap();
    assert!(meta_text.starts_with("mw-world-save 2\n"));
    assert!(meta_text.contains("base:rock"));
    assert!(dir_fs.read("backup.v1.0000/world.txt").is_ok());
}
