//! 请求与后台复制之间显式切代，不靠线程调度或睡眠碰运气。

use super::*;
use crate::backup::{list_backups, BACKUPS_DIR};
use crate::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Registry};
use std::sync::mpsc;

struct World {
    path: PathBuf,
    reg: Registry,
}

impl World {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mw-snapshot-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let mut store = DirStore::create(&path, &reg, WorldMeta::default()).unwrap();
        store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
        store.write_state("chests", b"abc").unwrap();
        store.flush().unwrap();
        fs::write(path.join("map.bin"), b"first").unwrap();
        Self { path, reg }
    }

    fn advance(&self) {
        let mut other = DirStore::open(&self.path, &self.reg).unwrap();
        for n in 0..4 {
            other.write_state("chests", &[n; 4]).unwrap();
        }
        fs::write(self.path.join("map.bin"), b"second").unwrap();
    }

    fn check(&self, name: &str) {
        let dir = self.path.join(BACKUPS_DIR).join(name);
        let mut saved = DirStore::open_readonly(&dir, &self.reg).unwrap();
        assert_eq!(saved.read_state("chests").unwrap().unwrap(), b"abc");
        assert_eq!(fs::read(dir.join("map.bin")).unwrap(), b"first");
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn during_commit(name: &str, link: Link) {
    let w = World::new(name);
    let old = files(&w.path)
        .unwrap()
        .find(|f| f.starts_with("state.chests."))
        .unwrap();
    let (resume, wait) = mpsc::channel();
    let handle = launch(w.path.clone(), 5, 0, link, move || wait.recv().unwrap());
    w.advance();
    assert!(!w.path.join(old).exists(), "前台须实际回收被备份的旧代");
    assert!(list_backups(&w.path).unwrap().is_empty());
    resume.send(()).unwrap();
    let backup = handle.join().unwrap().unwrap();
    w.check(&backup);
    let empty = w.path.join("restored");
    fs::create_dir(&empty).unwrap();
    crate::backup::copy_dir_files(&w.path.join(BACKUPS_DIR).join(backup), &empty, None, false)
        .unwrap();
    let mut fresh = DirStore::open(&empty, &w.reg).unwrap();
    assert_eq!(fresh.read_state("chests").unwrap().unwrap(), b"abc");
}

fn no_link(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[test]
fn capture_precedes_background_copy() {
    during_commit("link", |src, dst| fs::hard_link(src, dst));
}

#[test]
fn fallback_reads_the_pinned_generation() {
    during_commit("fallback", no_link);
}

#[test]
fn cancelled_and_failed_copies_leave_only_the_previous_backup() {
    let w = World::new("cancel");
    crate::backup::create_backup(&w.path, 1, 1).unwrap();
    let job = Frozen::capture(&w.path, "b.2", no_link).unwrap();
    let temp = job.temp.clone();
    drop(job);
    assert!(!temp.exists());

    let job = Frozen::capture(&w.path, "b.2", no_link).unwrap();
    let temp = job.temp.clone();
    // 让最后一个回退目标无法创建。此前已复制的文件也必须随目录清走。
    fs::create_dir(&job.readers.last().unwrap().1).unwrap();
    assert!(job.publish("b.2".into(), 1).is_err());
    assert!(!temp.exists());
    assert_eq!(list_backups(&w.path).unwrap(), ["b.1"]);
    w.check("b.1");
    w.advance();
    let next = create_backup_background(&w.path, 2, 1).join().unwrap();
    assert_eq!(next.unwrap(), "b.2");
    assert_eq!(list_backups(&w.path).unwrap(), ["b.2"]);
}

#[test]
fn duplicate_stamp_cannot_remove_another_jobs_files() {
    let w = World::new("stamp");
    let first = Frozen::capture(&w.path, "b.5", no_link).unwrap();
    w.advance();
    let later = Frozen::capture(&w.path, "b.5", no_link).unwrap();
    assert_ne!(first.temp, later.temp);
    first.publish("b.5".into(), 0).unwrap();
    assert!(later.publish("b.5".into(), 0).is_err());
    assert_eq!(fs::read_dir(w.path.join(BACKUPS_DIR)).unwrap().count(), 1);
    w.check("b.5");
}

#[test]
fn bounded_fallback_preserves_inherited_and_other_dimension_files() {
    use crate::generation::GenStore;
    let w = World::new("dims");
    let mut g = GenStore::open(DirIo::new(&w.path).unwrap()).unwrap();
    let mut tx = g.begin_commit();
    for i in 0..MAX_OPEN + 4 {
        tx.put_domain_in("base-test", &format!("key-{i}"), vec![i as u8]);
    }
    tx.declare_dim("base-empty");
    let expected = tx.commit(0).unwrap();
    let job = Frozen::capture(&w.path, "b.6", no_link).unwrap();
    assert_eq!(job.readers.len(), MAX_OPEN);
    drop(g);
    w.advance();
    job.publish("b.6".into(), 0).unwrap();
    w.check("b.6");
    let path = w.path.join(BACKUPS_DIR).join("b.6");
    let io = DirIo::open_readonly(&path).unwrap();
    let count = io.list().unwrap().len();
    let g = GenStore::open(io).unwrap();
    let m = g.manifest().unwrap();
    assert_eq!(m.gen, expected);
    assert!(m.dims.contains("base-empty"));
    assert_eq!(count, m.files().count() + 3); // 清单、桩、地图
    for i in 0..MAX_OPEN + 4 {
        assert_eq!(
            g.read_domain_in("base-test", &format!("key-{i}"))
                .unwrap()
                .unwrap(),
            [i as u8]
        );
    }
}

#[test]
fn no_valid_generation_does_not_publish_an_empty_backup() {
    let w = World::new("missing");
    for name in files(&w.path).unwrap().filter(|n| n.ends_with(".manifest")) {
        fs::remove_file(w.path.join(name)).unwrap();
    }
    let result = create_backup_background(&w.path, 5, 0).join().unwrap();
    assert!(result.is_err());
    assert_eq!(fs::read_dir(w.path.join(BACKUPS_DIR)).unwrap().count(), 0);
}

#[test]
fn legacy_and_mutable_files_are_snapshotted_without_links() {
    let w = World::new("legacy");
    let dir = w.path.join("legacy");
    let mut store = DirStore::create_legacy(&dir, &w.reg, WorldMeta::default()).unwrap();
    store.write_state("chests", b"abc").unwrap();
    store.flush().unwrap();
    for file in [".mw-lock", "old.corrupt", "file.tmp", ".tmp-1", "map.bin"] {
        fs::write(dir.join(file), b"before").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("map.bin", dir.join("pointer")).unwrap();
    let job = Frozen::capture(&dir, "b.1", |_, _| panic!("旧布局不应链接")).unwrap();
    store.write_state("chests", b"changed").unwrap();
    store.flush().unwrap();
    fs::write(dir.join("map.bin"), b"changed").unwrap();
    job.publish("b.1".into(), 0).unwrap();
    let backup = dir.join(BACKUPS_DIR).join("b.1");
    for file in [".mw-lock", "file.tmp", ".tmp-1", "pointer"] {
        assert!(!backup.join(file).exists());
    }
    assert_eq!(fs::read(backup.join("old.corrupt")).unwrap(), b"before");
    assert_eq!(fs::read(backup.join("map.bin")).unwrap(), b"before");
    let mut saved = DirStore::open_readonly(&backup, &w.reg).unwrap();
    assert_eq!(saved.read_state("chests").unwrap().unwrap(), b"abc");
}

#[cfg(unix)]
#[test]
fn dropping_a_draft_releases_hard_links() {
    use std::os::unix::fs::MetadataExt;
    let w = World::new("cleanup");
    let old = files(&w.path)
        .unwrap()
        .find(|f| f.starts_with("state.chests."))
        .unwrap();
    let path = w.path.join(old);
    let count = || fs::metadata(&path).unwrap().nlink();
    let before = count();
    let job = Frozen::capture(&w.path, "b.7", |a, b| fs::hard_link(a, b)).unwrap();
    assert_eq!(count(), before + 1);
    drop(job);
    assert_eq!(count(), before);
    assert!(list_backups(&w.path).unwrap().is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn exhausted_descriptors_release_partial_capture() {
    const CHILD: &str = "MW_BACKUP_FD_CHILD";
    if std::env::var_os(CHILD).is_none() {
        // 仅对子进程限额，不能干扰同一测试进程中的其他并发用例。
        let result = std::process::Command::new("sh")
            .args(["-c", r#"ulimit -n 16 && exec "$0" --exact "$1""#])
            .arg(std::env::current_exe().unwrap())
            .arg("backup_link::tests::exhausted_descriptors_release_partial_capture")
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(
            result.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let w = World::new("fd");
    let mut store = DirStore::open(&w.path, &w.reg).unwrap();
    store.begin_batch();
    for i in 0..MAX_OPEN {
        store.write_state(&format!("slot-{i}"), b"data").unwrap();
    }
    store.flush().unwrap();
    drop(store);
    let result = Frozen::capture(&w.path, "b.8", no_link);
    // Linux EMFILE，已打开一批回退句柄，侧车也已经复制。
    assert!(matches!(result, Err(SaveError::Io(e)) if e.raw_os_error() == Some(24)));
    assert_eq!(fs::read_dir(w.path.join(BACKUPS_DIR)).unwrap().count(), 0);
}
