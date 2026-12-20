//! 存读档错误、坏域、坏区域与诊断模块列表的可见性测试。

use mw_play::{SaveNotice, VoxelGame};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_stream::StreamConfig;
use mw_world::Registry;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-alerts-{name}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn seed_legacy(dir: &Path, seed: i64) {
    let mut meta = WorldMeta {
        seed,
        spawn: Some([0, 64, 0]),
        ..Default::default()
    };
    meta.records.insert("overrides".into(), String::new());
    let mut store = DirStore::create_legacy(dir, &Registry::new(), meta).unwrap();
    store.flush().unwrap();
}

#[test]
fn corrupt_state_domain_emits_visible_notice_and_keeps_corrupt_copy() {
    let d = temp_dir("bad-domain");
    seed_legacy(&d, 2026);

    let broken = b"MWST\x01corrupt-sample";
    fs::write(d.join("state.sample.mws"), broken).unwrap();

    let mut reopened = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    let notices = reopened.take_save_notices();
    assert!(
        notices.iter().any(|n| match n {
            SaveNotice::Quarantined(file) => file == "state.sample.mws.corrupt",
            SaveNotice::ReadProblem(reason) => reason.contains("sample"),
            _ => false,
        }),
        "expected sample corruption notice, got {notices:?}"
    );
    assert_eq!(
        fs::read(d.join("state.sample.mws.corrupt")).unwrap(),
        broken
    );
    let _ = fs::remove_dir_all(d);
}

#[test]
fn corrupt_chest_refuses_open_and_keeps_the_original_in_place() {
    let d = temp_dir("bad-chest");
    seed_legacy(&d, 2026);
    let original_meta = fs::read(d.join("world.txt")).unwrap();
    let file = d.join("state.chests.mws");
    let broken = b"MWST\x01corrupt-chests";
    fs::write(&file, broken).unwrap();
    let Err(e) = VoxelGame::open(Some(d.clone()), 999, cfg()) else {
        panic!("不能以空箱覆盖损坏的存档");
    };
    assert!(e.contains("chests"), "{e}");
    assert_eq!(fs::read(file).unwrap(), broken);
    assert_eq!(fs::read(d.join("world.txt")).unwrap(), original_meta);
    assert!(!d.join("save.1.manifest").exists());
    let _ = fs::remove_dir_all(d);
}

#[test]
fn corrupt_region_file_emits_visible_notice_and_keeps_corrupt_copy() {
    let d = temp_dir("bad-region");
    seed_legacy(&d, 2026);
    let region_name = "r.0.0.0.mwr".to_string();
    let corrupt_name = "r.0.0.0.corrupt".to_string();

    let broken = b"not-a-valid-region-file";
    fs::write(d.join(&region_name), broken).unwrap();
    // 迁移可能先隔离坏文件，正常读取路径则由区块加载器报告损坏。
    let migrated = format!("{region_name}.corrupt");
    let reported = |n: &SaveNotice| match n {
        SaveNotice::Quarantined(file) => file == &migrated,
        SaveNotice::ReadProblem(reason) => reason.contains(&region_name),
        _ => false,
    };

    let mut reopened = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    let mut seen = reopened.take_save_notices();
    for _ in 0..80 {
        let out = reopened.frame(&FrameInput::default(), 0.016);
        seen.extend(out.save_notices);
        if seen.iter().any(reported) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        seen.iter().any(reported),
        "expected corrupt region notice for {region_name}, got {seen:?}"
    );
    let preserved = fs::read(d.join(migrated)).or_else(|_| fs::read(d.join(corrupt_name)));
    assert_eq!(preserved.unwrap(), broken);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn autosave_write_failure_surfaces_as_frame_notice() {
    let d = temp_dir("write-fail");
    let mut game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    game.save().unwrap();

    // 在下一代清单路径预置同名目录，在任何权限（含 root）下都会让提交改名失败。
    let max_gen = fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("save.")?
                .strip_suffix(".manifest")?
                .parse::<u64>()
                .ok()
        })
        .max()
        .expect("generational save should have a manifest");
    fs::create_dir(d.join(format!("save.{}.manifest", max_gen + 1))).unwrap();

    let out = game.frame(&FrameInput::default(), 31.0);
    assert!(
        out.save_notices
            .iter()
            .any(|n| matches!(n, SaveNotice::AutosaveFailed(_))),
        "expected autosave failure notice, got {:?}",
        out.save_notices
    );
    let _ = fs::remove_dir_all(d);
}

#[test]
fn enabled_modules_is_non_empty_and_sorted() {
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let modules = game.enabled_modules();
    assert!(
        !modules.is_empty(),
        "base world should report enabled modules"
    );
    let mut sorted = modules.clone();
    sorted.sort();
    assert_eq!(modules, sorted);
}
