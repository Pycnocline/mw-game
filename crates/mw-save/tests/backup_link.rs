//! 备份硬链接与后台创建。

use mw_save::backup::{create_backup, list_backups, restore_backup, BACKUPS_DIR};
use mw_save::{create_backup_background, ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};

fn world(name: &str) -> (std::path::PathBuf, Registry) {
    let dir = std::env::temp_dir().join(format!("mw-bk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut s = DirStore::create(&dir, &reg, WorldMeta::default()).unwrap();
    s.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    s.write_state("chests", b"abc").unwrap();
    s.flush().unwrap();
    (dir, reg)
}

#[cfg(unix)]
#[test]
fn backup_hard_links_immutable_generation_files() {
    use std::os::unix::fs::MetadataExt;
    let (dir, _) = world("link");
    let name = create_backup(&dir, 1, 0).unwrap();
    let b = dir.join(BACKUPS_DIR).join(&name);
    let region = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("r.") && n.ends_with(".mwr"))
        .unwrap();
    assert_eq!(
        std::fs::metadata(dir.join(&region)).unwrap().ino(),
        std::fs::metadata(b.join(&region)).unwrap().ino()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn background_backup_restores_and_survives_later_generations() {
    let (dir, reg) = world("bg");
    let handle = create_backup_background(&dir, 5, 0);
    let mut s = DirStore::open(&dir, &reg).unwrap();
    for i in 0..3u8 {
        s.write_state("chests", &[i; 4]).unwrap();
    }
    assert_eq!(handle.join().unwrap().unwrap(), "b.5");
    assert_eq!(list_backups(&dir).unwrap(), vec!["b.5".to_string()]);
    drop(s);
    restore_backup(&dir, "b.5", 6).unwrap();
    let mut r = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(r.read_state("chests").unwrap().unwrap(), b"abc");
    let _ = std::fs::remove_dir_all(dir);
}
