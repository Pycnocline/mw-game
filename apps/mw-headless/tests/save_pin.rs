//! 无窗口宿主加载入口的存档版本门禁与生成器钉选校验测试。

use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "mw-headless-pin-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn load(&self, save_name: &str) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_mw-headless"))
            .current_dir(&self.0)
            .args(["--load", save_name, "--steps", "0"])
            .output()
            .unwrap();
        let text = if out.status.success() {
            String::from_utf8(out.stdout).unwrap()
        } else {
            String::from_utf8(out.stderr).unwrap()
        };
        (out.status.success(), text)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn load_refuses_future_format_pending_journal_and_unknown_generator_pin() {
    let dir = Temp::new();
    let future = dir.0.join("future");
    fs::create_dir(&future).unwrap();
    fs::write(
        future.join("world.txt"),
        "mw-world-save 99\nseed 7\nnames 1\nbase:air\n",
    )
    .unwrap();
    let (ok, err) = dir.load("future");
    assert!(!ok);
    assert!(err.contains("TooNew"), "{err}");

    let journal = dir.0.join("journal");
    let store = DirStore::create_legacy(&journal, &Registry::new(), WorldMeta::default()).unwrap();
    drop(store);
    fs::write(
        journal.join("migrate.journal"),
        b"backup.v1.0001\nworld.txt\nprepare\n",
    )
    .unwrap();
    let (ok, err) = dir.load("journal");
    assert!(!ok);
    assert!(err.contains("迁移"), "{err}");

    let bad_pin = dir.0.join("bad-pin");
    let store = DirStore::create_legacy(
        &bad_pin,
        &Registry::new(),
        WorldMeta {
            seed: 9,
            records: [("generator.version".into(), "99".into())].into(),
            ..WorldMeta::default()
        },
    )
    .unwrap();
    drop(store);
    let (ok, err) = dir.load("bad-pin");
    assert!(!ok);
    assert!(err.contains("99"), "{err}");

    let zero_pin = dir.0.join("zero-pin");
    let store = DirStore::create_legacy(
        &zero_pin,
        &Registry::new(),
        WorldMeta {
            seed: 9,
            records: [("generator.version".into(), "0".into())].into(),
            ..WorldMeta::default()
        },
    )
    .unwrap();
    drop(store);
    let (ok, err) = dir.load("zero-pin");
    assert!(!ok);
    assert!(err.contains("生成器版本"), "{err}");
}
