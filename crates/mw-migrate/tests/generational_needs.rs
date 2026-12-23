//! 验证 `mw-migrate` 能正确识别代文件桩：放行有效代文件、拒绝更高清单版本、检出迁移日志。

use mw_migrate::{
    current_targets, needs_upgrade, open_or_upgrade, DirFs, Options, Refusal, Registry,
};
use mw_save::{DirStore, StateStore, WorldMeta};
use mw_world::Registry as BlockRegistry;
use std::fs;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-mig-gen-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn needs_upgrade_and_open_accept_generational_save() {
    let d = dir("ok");
    let mut s = DirStore::create_generational(
        &d,
        &BlockRegistry::new(),
        WorldMeta {
            seed: 12,
            ..Default::default()
        },
    )
    .unwrap();
    s.write_state("chests", b"raw-payload-no-mwst").unwrap();
    drop(s);

    let fs = DirFs::new(&d);
    assert_eq!(needs_upgrade(&fs, &current_targets()), Ok(false));

    let opened = open_or_upgrade(
        &d,
        &Registry::default(),
        &current_targets(),
        &Options::default(),
        |p| DirStore::open(p, &BlockRegistry::new()),
        |_| Ok(()),
    )
    .unwrap();
    assert!(opened.upgrade.is_none());
    assert!(opened.store.is_generational());
    assert_eq!(opened.store.meta().seed, 12);
    drop(opened);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn needs_upgrade_rejects_future_manifest_version_and_detects_journal() {
    let d = dir("future");
    let _ = DirStore::create_generational(
        &d,
        &BlockRegistry::new(),
        WorldMeta {
            seed: 3,
            ..Default::default()
        },
    )
    .unwrap();

    let future = mw_save::generation::MAX_MANIFEST_VERSION + 1;
    let text = format!("mw-save-manifest {future}\ngen 2\n");
    fs::write(d.join("save.2.manifest"), text).unwrap();
    let err = needs_upgrade(&DirFs::new(&d), &current_targets()).unwrap_err();
    assert!(
        matches!(err, Refusal::TooNew { found, .. } if found == future),
        "{err:?}"
    );

    fs::remove_file(d.join("save.2.manifest")).unwrap();
    fs::write(d.join("migrate.journal"), "pending").unwrap();
    assert_eq!(needs_upgrade(&DirFs::new(&d), &current_targets()), Ok(true));
    let _ = fs::remove_dir_all(&d);
}
