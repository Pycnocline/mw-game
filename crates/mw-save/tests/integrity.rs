//! 存档完整性回归测试：不可读区域、刷盘顺序与脏集保留、严格解析、只读查询与另存清理。

use mw_save::{encode_chunk, region_v2::REGION_V2_VERSION, ChunkStore, DirStore};
use mw_save::{SaveError, StateStore, WorldMeta, FORMAT_VERSION};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Registry};
use std::fs;
use std::path::PathBuf;

fn uniform_at(store: &mut DirStore, pos: ChunkPos) -> Option<BlockId> {
    store.get(pos).unwrap().unwrap().uniform()
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-save-integrity-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn registry(order: &[&str]) -> Registry {
    let mut r = Registry::new();
    for (i, n) in order.iter().enumerate() {
        r.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
            .unwrap();
    }
    r
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

fn build_region(version: u32, entries: &[(ChunkPos, Vec<u8>)], trailing: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"MWRG");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (p, data) in entries {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }
    out.extend_from_slice(trailing);
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

#[test]
fn unreadable_region_returns_err_and_refuses_overwrite() {
    let dir = temp("unreadable-region");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    store.flush().unwrap();

    // 用同名目录模拟不可读区域文件，在 root 下也能稳定触发 EISDIR。
    let region_path = dir.join("r.0.0.0.mwr");
    fs::remove_file(&region_path).unwrap();
    fs::create_dir(&region_path).unwrap();

    let mut store = DirStore::open(&dir, &reg).unwrap();
    assert!(matches!(
        store.get(ChunkPos::new(0, 0, 0)),
        Err(SaveError::Io(_))
    ));
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    assert!(matches!(store.flush(), Err(SaveError::Io(_))));
    assert!(region_path.is_dir());
    assert!(store.fork_terrain(temp("unreadable-fork"), &reg).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn put_during_unreadable_region_merges_after_recovery() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp("transient-unreadable");
    let reg = registry(&["stone", "dirt"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    let (a, b) = (ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0));
    store.put(a, &Chunk::filled(BlockId(1)));
    store.flush().unwrap();

    let region_path = dir.join("r.0.0.0.mwr");
    fs::set_permissions(&region_path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&region_path).is_ok() {
        // 特权账号可忽略 0o000 权限位，跳过本用例。
        fs::set_permissions(&region_path, fs::Permissions::from_mode(0o644)).unwrap();
        let _ = fs::remove_dir_all(&dir);
        return;
    }

    let mut store = DirStore::open(&dir, &reg).unwrap();
    assert!(matches!(store.get(a), Err(SaveError::Io(_))));
    store.put(b, &Chunk::filled(BlockId(2)));
    assert!(matches!(store.flush(), Err(SaveError::Io(_))));

    // 恢复权限后刷盘，原区块与新增区块必须同时保留。
    fs::set_permissions(&region_path, fs::Permissions::from_mode(0o644)).unwrap();
    store.flush().unwrap();
    let mut reopened = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(uniform_at(&mut reopened, a), Some(BlockId(1)));
    assert_eq!(uniform_at(&mut reopened, b), Some(BlockId(2)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn flush_writes_meta_first_and_retains_dirty_on_failure() {
    let dir = temp("flush-order");
    let old = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &old, WorldMeta::default()).unwrap();
    let (a, b) = (ChunkPos::new(0, 0, 0), ChunkPos::new(8, 0, 0));
    store.put(a, &Chunk::filled(BlockId(1)));
    store.flush().unwrap();

    let new = registry(&["stone", "ore"]);
    let ore = new.lookup("base:ore").unwrap();
    let mut store = DirStore::open(&dir, &new).unwrap();
    assert!(store.get(a).unwrap().is_some());

    // 让 r.0.0.0.mwr 换名失败，验证 world.txt 已先落盘且未写完区域留在 dirty。
    let r0 = dir.join("r.0.0.0.mwr");
    fs::remove_file(&r0).unwrap();
    fs::create_dir(&r0).unwrap();

    store.put(a, &Chunk::filled(ore));
    store.put(b, &Chunk::filled(BlockId(1)));
    assert!(matches!(store.flush(), Err(SaveError::Io(_))));

    let meta_text = fs::read_to_string(dir.join("world.txt")).unwrap();
    assert!(meta_text.contains("base:ore"));
    assert!(store.fork_terrain(temp("flush-dirty-fork"), &new).is_err());

    // 解除阻碍后重试 flush，两个脏区域都应成功落盘。
    fs::remove_dir(&r0).unwrap();
    store.flush().unwrap();
    let mut reopened = DirStore::open(&dir, &new).unwrap();
    assert_eq!(uniform_at(&mut reopened, a), Some(ore));
    assert_eq!(uniform_at(&mut reopened, b), Some(BlockId(1)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn region_decode_rejects_zero_version_duplicates_and_trailing_bytes() {
    let dir = temp("region-decode");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    store.flush().unwrap();
    let store = DirStore::open(&dir, &reg).unwrap();
    let pos = ChunkPos::new(0, 0, 0);
    let data = encode_chunk(&Chunk::filled(BlockId(1)), &|id| id);
    let path = dir.join("r.0.0.0.mwr");

    let zero_ver = build_region(0, &[(pos, data.clone())], &[]);
    fs::write(&path, zero_ver).unwrap();
    assert!(matches!(
        store.read_checked(pos),
        Err(SaveError::Corrupt(_))
    ));
    let future_ver = build_region(REGION_V2_VERSION + 1, &[(pos, data.clone())], &[]);
    fs::write(&path, future_ver).unwrap();
    assert!(matches!(
        store.read_checked(pos),
        Err(SaveError::Version(v)) if v == REGION_V2_VERSION + 1
    ));
    let dup = build_region(1, &[(pos, data.clone()), (pos, data.clone())], &[]);
    fs::write(&path, dup).unwrap();
    assert!(matches!(
        store.read_checked(pos),
        Err(SaveError::Corrupt(_))
    ));
    let trailing = build_region(1, &[(pos, data.clone())], &[0x42]);
    fs::write(&path, trailing).unwrap();
    assert!(matches!(
        store.read_checked(pos),
        Err(SaveError::Corrupt(_))
    ));
    let valid = build_region(1, &[(pos, data)], &[]);
    fs::write(&path, valid).unwrap();
    assert_eq!(
        store.read_checked(pos).unwrap().unwrap().uniform(),
        Some(BlockId(1))
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn meta_rejects_bad_header_zero_version_and_malformed_spawn() {
    let now = |rest: &str| format!("mw-world-save {FORMAT_VERSION}{rest}");
    for bad in [
        "mw-world-save 0\nseed 1\n".to_string(),
        "mw-world-save1\nseed 1\n".into(),
        "mw-world-save  1\nseed 1\n".into(),
        now(" extra\nseed 1\n"),
        now("\nseed 1\nspawn 1 bad 2 x 3\n"),
        now("\nseed 1\nspawn 1 2\n"),
        now("\nseed 1\nspawn 1 2 3 4\n"),
    ] {
        assert!(
            matches!(WorldMeta::from_text(&bad), Err(SaveError::Corrupt(_))),
            "expected Corrupt for {bad:?}"
        );
    }
    assert!(matches!(
        WorldMeta::from_text("mw-world-save 2\nseed 1\n"),
        Err(SaveError::Version(2))
    ));
    let ok = WorldMeta::from_text(&now("\nseed 1\nspawn -1 2 3\n")).unwrap();
    assert_eq!(ok.spawn, Some([-1, 2, 3]));
}

#[test]
fn read_state_handles_missing_and_unreadable() {
    let dir = temp("state-io");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    assert!(store.read_state("missing").unwrap().is_none());

    fs::create_dir(dir.join("state.bad.mws")).unwrap();
    assert!(matches!(store.read_state("bad"), Err(SaveError::Io(_))));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_checked_preserves_corrupt_file() {
    let dir = temp("read-checked-corrupt");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    store.flush().unwrap();
    let store = DirStore::open(&dir, &reg).unwrap();
    let path = dir.join("r.0.0.0.mwr");
    let raw = b"corrupt-region-bytes";
    fs::write(&path, raw).unwrap();

    assert!(matches!(
        store.read_checked(ChunkPos::new(0, 0, 0)),
        Err(SaveError::Corrupt(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert!(!dir.join("r.0.0.0.corrupt").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fork_terrain_rejects_existing_and_dirty_and_cleans_up_on_failure() {
    let dir = temp("fork-src");
    let existing = temp("fork-existing");
    let partial = temp("fork-partial");
    let reg = registry(&["stone"]);

    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    let _existing_store = DirStore::create_legacy(&existing, &reg, WorldMeta::default()).unwrap();

    // 脏区块拒绝另存。
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    assert!(matches!(
        store.fork_terrain(&partial, &reg),
        Err(SaveError::Corrupt(_))
    ));
    assert!(!partial.exists());

    // 已有存档目录拒绝另存且不删原目录。
    store.flush().unwrap();
    assert!(matches!(
        store.fork_terrain(&existing, &reg),
        Err(SaveError::Corrupt(_))
    ));
    assert!(existing.join("world.txt").exists());

    // 中途校验失败时清理新建目标目录。
    let bad_region = dir.join("r.1.0.0.mwr");
    fs::write(&bad_region, b"not-a-region").unwrap();
    assert!(store.fork_terrain(&partial, &reg).is_err());
    assert!(!partial.exists());

    // 修复后可复用同一目标路径另存成功。
    fs::remove_file(&bad_region).unwrap();
    let mut forked = store.fork_terrain(&partial, &reg).unwrap();
    assert_eq!(
        uniform_at(&mut forked, ChunkPos::new(0, 0, 0)),
        Some(BlockId(1))
    );

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&existing);
    let _ = fs::remove_dir_all(&partial);
}
