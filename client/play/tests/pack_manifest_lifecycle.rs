//! 玩法包清单接入单机建档、读档、休眠保留、冲突拒载与旧档恢复集成测试。

#[cfg(any(
    feature = "vault",
    all(feature = "farm", feature = "combat", feature = "husbandry")
))]
use mw_play::resolve_pack_plan;
use mw_play::{
    MissingPackPolicy, PackConfig, PackRequirements, VoxelGame, ENGINE_VERSION,
    SAVED_PACKS_RECORD_KEY,
};
#[cfg(all(feature = "farm", feature = "combat", feature = "husbandry"))]
use mw_play::{SaveNotice, SavedPacks};
use mw_save::{read_world_meta, ChunkStore};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-pack-1144-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn stream_cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn open_with(
    dir: PathBuf,
    packs: PackConfig,
    policy: MissingPackPolicy,
) -> Result<VoxelGame, String> {
    VoxelGame::open_with_policy(
        &Models::default(),
        Some(dir),
        2026,
        stream_cfg(),
        mw_play::WorldProfile::stable(),
        packs,
        mw_play::ThreadBudget {
            sim: 1,
            chunks: 1,
            reserved: 1,
        },
        policy,
    )
}

#[test]
fn empty_sandbox_pack_config_creates_saves_and_reloads() {
    let dir = temp_dir("sandbox");
    let mut game = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::Refuse,
    )
    .unwrap();
    assert!(game.pack_plan().is_empty());
    assert!(game.saved_packs().is_empty());
    assert_eq!(
        game.pack_requirements(),
        &PackRequirements::empty(ENGINE_VERSION)
    );
    game.save().unwrap();
    drop(game);

    let meta = read_world_meta(&dir).unwrap();
    assert_eq!(
        meta.records.get(SAVED_PACKS_RECORD_KEY).map(String::as_str),
        Some("")
    );

    let reopened = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::Refuse,
    )
    .unwrap();
    assert!(reopened.pack_plan().is_empty());
    assert!(reopened.saved_packs().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_save_without_packs_record_recovers_and_persists_on_save() {
    let dir = temp_dir("legacy");
    let mut game = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::Refuse,
    )
    .unwrap();
    game.save().unwrap();
    drop(game);

    // 使用独立 DirStore 移除 packs 记录以模拟旧档（避免 VoxelGame::drop 自动写回）。
    let mut store = mw_save::DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
    store
        .update_meta(|m| {
            m.records.remove(SAVED_PACKS_RECORD_KEY);
        })
        .unwrap();
    store.flush().unwrap();
    drop(store);
    assert!(!read_world_meta(&dir)
        .unwrap()
        .records
        .contains_key(SAVED_PACKS_RECORD_KEY));

    let mut reopened = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::Refuse,
    )
    .unwrap();
    reopened.save().unwrap();
    assert!(read_world_meta(&dir)
        .unwrap()
        .records
        .contains_key(SAVED_PACKS_RECORD_KEY));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(all(feature = "farm", feature = "combat", feature = "husbandry"))]
#[test]
fn combinations_missing_policy_dormant_preservation_and_order_parity() {
    let combo = PackConfig::from_flags(false, false, true, false, true);
    let plan = resolve_pack_plan(&combo).unwrap();
    let ids: Vec<&str> = plan.ordered.iter().map(|p| p.id).collect();
    // 战斗开关带经济包。
    assert_eq!(ids, vec!["combat", "economy", "farm"]);

    // 与底座 resolve_packs 逆序输入核对加载顺序逐项一致。
    let direct = mw_runtime::resolve_packs(
        ENGINE_VERSION,
        &[
            mw_play::FARM_MANIFEST,
            mw_mod_economy::MANIFEST,
            mw_play::COMBAT_MANIFEST,
        ],
    )
    .unwrap();
    assert_eq!(plan, direct);

    let dir = temp_dir("combo");
    let mut game = open_with(dir.clone(), combo, MissingPackPolicy::Refuse).unwrap();
    game.save().unwrap();
    drop(game);

    let meta = read_world_meta(&dir).unwrap();
    let raw = meta.records.get(SAVED_PACKS_RECORD_KEY).unwrap();
    assert_eq!(raw, "combat@0.2.0,economy@0.2.0,farm@0.2.0");

    // 缺少已存包时 Refuse 必须明确报错。
    let err = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::Refuse,
    )
    .err()
    .expect("missing packs must be refused");
    assert!(err.contains("combat"), "{err}");

    // KeepDormant 必须提示休眠包并在再次存档后保留记录。
    let mut dormant = open_with(
        dir.clone(),
        PackConfig::sandbox_only(),
        MissingPackPolicy::KeepDormant,
    )
    .unwrap();
    let notices = dormant.take_save_notices();
    let dormant_names: Vec<String> = notices
        .into_iter()
        .filter_map(|n| match n {
            SaveNotice::DormantPack(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(dormant_names, vec!["combat", "economy", "farm"]);
    assert!(dormant.pack_requirements().required.is_empty());
    dormant.save().unwrap();
    drop(dormant);

    let saved = SavedPacks::decode_text(
        read_world_meta(&dir)
            .unwrap()
            .records
            .get(SAVED_PACKS_RECORD_KEY)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(saved.version_of("combat"), Some(ENGINE_VERSION));
    assert_eq!(saved.version_of("economy"), Some(ENGINE_VERSION));
    assert_eq!(saved.version_of("farm"), Some(ENGINE_VERSION));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "vault")]
#[test]
fn vault_without_factory_reports_dependency_error() {
    let bad = PackConfig::from_flags(false, true, false, false, false);
    let err = resolve_pack_plan(&bad).unwrap_err();
    assert!(err.contains("工厂"), "{err}");
}
