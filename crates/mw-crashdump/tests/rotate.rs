use mw_crashdump::{prune, write_dump, DumpConfig};
use std::fs;
use std::path::PathBuf;

fn temp(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-crashdump-{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn disabled_writes_nothing() {
    let dir = temp("off").join("dumps");
    let cfg = DumpConfig::new(&dir);
    assert!(write_dump(&cfg, 1).unwrap().is_none());
    assert!(!dir.exists());
}

#[test]
fn prune_keeps_newest_by_count_and_ignores_other_files() {
    let dir = temp("count");
    for i in 1..=4 {
        fs::write(dir.join(format!("crash-{i}.dmp")), vec![0u8; 10]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    fs::write(dir.join("crash-1.txt"), "keep").unwrap();
    assert_eq!(prune(&dir, 2, u64::MAX).unwrap(), 2);
    assert!(!dir.join("crash-1.dmp").exists() && !dir.join("crash-2.dmp").exists());
    assert!(dir.join("crash-3.dmp").exists() && dir.join("crash-4.dmp").exists());
    assert!(dir.join("crash-1.txt").exists());
}

#[test]
fn prune_enforces_total_bytes_and_missing_dir() {
    let dir = temp("bytes");
    for i in 1..=3 {
        fs::write(dir.join(format!("crash-{i}.dmp")), vec![0u8; 100]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert_eq!(prune(&dir, 10, 150).unwrap(), 2);
    assert!(dir.join("crash-3.dmp").exists());
    assert_eq!(prune(&dir.join("none"), 1, 1).unwrap(), 0);
}
