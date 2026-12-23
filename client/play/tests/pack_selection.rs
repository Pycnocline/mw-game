//! 自动开档必须恢复上次启用组合，休眠记录只参与兼容性校验。

use mw_pack_host::ACTIVE_KEY;
use mw_play::{
    default_items, read_saved_pack_config, resolve_pack_plan, PackConfig, SaveNotice, VoxelGame,
    WorldProfile, SAVED_PACKS_RECORD_KEY,
};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-select-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn cfg() -> StreamConfig {
    StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..Default::default()
    }
}

fn sandbox(path: &Path) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Models::default(),
        Some(path.to_owned()),
        2,
        cfg(),
        WorldProfile::test(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn change_records(path: &Path, active: Option<&str>, history: Option<&str>) {
    let mut store = DirStore::open(path, &mw_world::Registry::new()).unwrap();
    store
        .update_meta(|m| {
            for (key, value) in [(ACTIVE_KEY, active), (SAVED_PACKS_RECORD_KEY, history)] {
                match value {
                    Some(v) => {
                        m.records.insert(key.into(), v.into());
                    }
                    None => {
                        m.records.remove(key);
                    }
                }
            }
        })
        .unwrap();
    store.flush().unwrap();
}

#[test]
fn automatic_reopen_preserves_empty_selection_and_dormant_versions() {
    let path = dir("empty");
    drop(sandbox(&path));
    let history = "farm@9.0.0,other@0.1.0";
    change_records(&path, Some(""), Some(history));
    assert!(resolve_pack_plan(&read_saved_pack_config(&path))
        .unwrap()
        .is_empty());
    let mut game = VoxelGame::open(Some(path.clone()), 0, cfg()).unwrap();
    assert!(game.pack_requirements().required.is_empty());
    assert_eq!(game.profile, WorldProfile::test());
    assert_eq!(game.saved_packs().encode_text(), history);
    assert!(game
        .take_save_notices()
        .iter()
        .any(|n| matches!(n, SaveNotice::DormantPack(id) if id == "other")));
    game.save().unwrap();
    drop(game);
    let records = read_world_meta(&path).unwrap().records;
    assert_eq!(records[ACTIVE_KEY], "");
    assert_eq!(records[SAVED_PACKS_RECORD_KEY], history);
    assert_eq!(
        WorldProfile::decode(&records["profile"]).unwrap(),
        WorldProfile::test()
    );
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn missing_or_broken_active_selection_fails_without_changing_metadata() {
    let path = dir("required");
    drop(sandbox(&path));
    for (active, history, cause) in [
        (Some("other@0.1.0"), Some(""), "other"),
        (None, Some("other@0.1.0"), "other"),
        (Some("broken"), Some(""), ACTIVE_KEY),
        (Some(""), Some("broken"), SAVED_PACKS_RECORD_KEY),
        #[cfg(feature = "factory")]
        (Some("machine@0.2.0"), Some(""), "不完整"),
        #[cfg(feature = "farm")]
        (Some("farm@0.2.0"), Some("farm@9.0.0"), "降级"),
    ] {
        change_records(&path, active, history);
        let before = read_world_meta(&path).unwrap();
        let err = VoxelGame::open(Some(path.clone()), 0, cfg())
            .err()
            .expect("应拒绝开档");
        assert!(err.contains(cause), "{err}");
        assert_eq!(read_world_meta(&path).unwrap(), before);
    }
    // 显式改选允许把缺失包转为休眠，保留两份记录中较新的版本。
    change_records(&path, Some("other@0.3.0"), Some("other@0.1.0"));
    let mut game = sandbox(&path);
    game.save().unwrap();
    drop(game);
    let meta = read_world_meta(&path).unwrap();
    assert_eq!(meta.records[ACTIVE_KEY], "");
    assert_eq!(meta.records[SAVED_PACKS_RECORD_KEY], "other@0.3.0");
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn legacy_packs_record_is_authoritative_and_missing_both_uses_defaults() {
    let path = dir("legacy");
    drop(sandbox(&path));
    change_records(&path, None, Some(""));
    let mut game = VoxelGame::open(Some(path.clone()), 0, cfg()).unwrap();
    assert!(game.pack_plan().is_empty());
    game.save().unwrap();
    drop(game);
    assert_eq!(read_world_meta(&path).unwrap().records[ACTIVE_KEY], "");
    change_records(&path, None, None);
    let game = VoxelGame::open(Some(path.clone()), 0, cfg()).unwrap();
    assert_eq!(
        game.pack_plan(),
        &resolve_pack_plan(&PackConfig::default()).unwrap()
    );
    let (defaults, _) = default_items().unwrap();
    // 物品一样不少；编号沿用存档记下的顺序，不一定是默认顺序。
    let keys = |items: &mw_items::ItemRegistry| {
        items
            .ids()
            .map(|id| items.get(id).key.clone())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(keys(&defaults), keys(game.items()));
    #[cfg(all(feature = "farm", feature = "combat", feature = "husbandry"))]
    {
        let index = |key| {
            defaults
                .ids()
                .position(|id| defaults.get(id).key == key)
                .unwrap()
        };
        assert!(index(mw_play::WOODEN_HOE) < index(mw_play::FODDER_ITEM));
        assert!(index(mw_play::FODDER_ITEM) < index(mw_play::WOODEN_SWORD));
    }
    drop(game);
    std::fs::remove_dir_all(path).unwrap();
}

#[cfg(feature = "farm")]
#[test]
fn unloading_updates_profile_and_active_key_without_losing_history() {
    let path = dir("farm");
    let mut game = VoxelGame::open_with_packs(
        &Models::default(),
        Some(path.clone()),
        2,
        cfg(),
        WorldProfile::test(),
        PackConfig::from_flags(false, false, true, false, false),
    )
    .unwrap();
    assert_eq!(
        game.profile.packs,
        std::collections::BTreeSet::from(["farm".to_string()])
    );
    let before = read_world_meta(&path).unwrap();
    assert_eq!(
        before.records[ACTIVE_KEY],
        format!("farm@{}", mw_play::ENGINE_VERSION)
    );
    assert_eq!(
        WorldProfile::decode(&before.records["profile"]).unwrap(),
        game.profile
    );
    assert!(game.unload_pack(mw_play::FARM_PACK_ID));
    assert!(game.pack_requirements().required.is_empty());
    assert!(game.profile.packs.is_empty());
    game.save().unwrap();
    drop(game);
    let reopened = VoxelGame::open(Some(path.clone()), 0, cfg()).unwrap();
    assert!(reopened.pack_plan().is_empty());
    assert_eq!(
        reopened.saved_packs().version_of("farm"),
        Some(mw_play::ENGINE_VERSION)
    );
    // 卸掉的包的物品只占住原编号，存档里的那些东西原样带着。
    let hoe = reopened.items().id(mw_play::WOODEN_HOE).expect("占位");
    assert!(reopened.items().get(hoe).name.starts_with("未知物品"));
    drop(reopened);
    std::fs::remove_dir_all(path).unwrap();
}
