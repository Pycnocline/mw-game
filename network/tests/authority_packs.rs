//! 权威服务端开服时的玩法包清单解析、`SavedPacks` 策略核对与旧档恢复测试。

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_runtime::{
    MissingPackPolicy, PackManifest, PackRequirements, SemVer, ENGINE_VERSION,
    SAVED_PACKS_RECORD_KEY,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::path::Path;

const TICKET: [u8; 32] = [7; 32];

fn make_save(dir: &Path, packs_record: Option<&str>) -> Result<()> {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut meta = WorldMeta::default();
    if let Some(raw) = packs_record {
        meta.records
            .insert(SAVED_PACKS_RECORD_KEY.to_owned(), raw.to_owned());
    }
    let mut store = DirStore::create(dir.to_path_buf(), &reg, meta)?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    Ok(())
}

fn grants() -> AuthorityGrants {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PlayerId(1), 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    g
}

const fn test_manifest(id: &'static str, version: SemVer) -> PackManifest {
    PackManifest {
        id,
        version,
        engine_min: ENGINE_VERSION,
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

#[test]
fn authority_empty_and_legacy_saves_open_and_persist_requirements() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    make_save(tmp.path(), None)?;
    let auth = AuthorityService::open(AuthorityConfig::new(tmp.path(), grants()))?;
    assert_eq!(
        auth.requirements(),
        &PackRequirements::empty(ENGINE_VERSION)
    );
    auth.save_at_boundary(tmp.path())?;
    drop(auth);

    let reopened = AuthorityService::open(AuthorityConfig::new(tmp.path(), grants()))?;
    assert_eq!(
        reopened.requirements(),
        &PackRequirements::empty(ENGINE_VERSION)
    );
    Ok(())
}

#[test]
fn authority_enforces_missing_pack_policy_and_excludes_dormant_from_requirements() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let combat = test_manifest("combat", ENGINE_VERSION);
    let farm = test_manifest("farm", ENGINE_VERSION);
    make_save(tmp.path(), None)?;

    let mut cfg = AuthorityConfig::new(tmp.path(), grants());
    cfg.packs = vec![farm, combat];
    let auth = AuthorityService::open(cfg)?;
    assert_eq!(auth.requirements().ordered_ids(), vec!["combat", "farm"]);
    auth.save_at_boundary(tmp.path())?;
    drop(auth);

    // 缺少 combat 与 farm 时 Refuse 必须拒开。
    let mut refuse = AuthorityConfig::new(tmp.path(), grants());
    refuse.missing_pack_policy = MissingPackPolicy::Refuse;
    let err = AuthorityService::open(refuse).err().expect("must refuse");
    assert!(err.to_string().contains("combat"), "{err}");

    // KeepDormant 可开服，且权威清单仅包含当前活跃包（不含休眠包）。
    let mut dormant_cfg = AuthorityConfig::new(tmp.path(), grants());
    dormant_cfg.packs = vec![farm];
    dormant_cfg.missing_pack_policy = MissingPackPolicy::KeepDormant;
    let dormant = AuthorityService::open(dormant_cfg)?;
    assert_eq!(dormant.requirements().ordered_ids(), vec!["farm"]);
    dormant.save_at_boundary(tmp.path())?;
    drop(dormant);

    // 仍保留 combat 休眠记录，再次以 Refuse 不带 combat 开服依然拒开。
    let mut still_refuse = AuthorityConfig::new(tmp.path(), grants());
    still_refuse.packs = vec![farm];
    still_refuse.missing_pack_policy = MissingPackPolicy::Refuse;
    assert!(AuthorityService::open(still_refuse).is_err());
    Ok(())
}

#[test]
fn authority_checks_singleplayer_saved_packs_record_when_no_runtime_meta() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    make_save(tmp.path(), Some("combat@0.2.0,farm@0.2.0"))?;

    let mut refuse = AuthorityConfig::new(tmp.path(), grants());
    refuse.missing_pack_policy = MissingPackPolicy::Refuse;
    let err = AuthorityService::open(refuse).err().expect("must refuse");
    assert!(err.to_string().contains("combat"), "{err}");

    let mut match_cfg = AuthorityConfig::new(tmp.path(), grants());
    match_cfg.packs = vec![
        test_manifest("farm", ENGINE_VERSION),
        test_manifest("combat", ENGINE_VERSION),
    ];
    match_cfg.missing_pack_policy = MissingPackPolicy::Refuse;
    let auth = AuthorityService::open(match_cfg)?;
    assert_eq!(auth.requirements().ordered_ids(), vec!["combat", "farm"]);
    Ok(())
}

fn update(dir: &Path, f: impl FnOnce(&mut WorldMeta)) -> Result<()> {
    let mut store = DirStore::open(dir, &Registry::new())?;
    store.begin_batch();
    store.update_meta(f)?;
    store.flush()?;
    Ok(())
}

#[test]
fn automatic_selection_distinguishes_history_from_explicit_empty() -> Result<()> {
    use mw_pack_host::ACTIVE_KEY;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let all = "combat@0.2.0,farm@0.2.0";
    make_save(dir, Some(all))?;
    let cfg = AuthorityConfig::from_saved(dir, grants());
    let host = AuthorityService::open(cfg.clone())?;
    assert_eq!(host.requirements().ordered_ids(), ["combat", "farm"]);
    host.save_at_boundary(dir)?;
    drop(host);
    update(dir, |meta| {
        meta.records.insert(ACTIVE_KEY.into(), String::new());
    })?;
    let empty = AuthorityService::open(cfg.clone())?;
    assert!(empty.requirements().required.is_empty());
    assert_eq!(empty.dormant_packs(), ["combat", "farm"]);
    empty.save_at_boundary(dir)?;
    drop(empty);
    let meta = mw_save::read_world_meta(dir)?;
    assert_eq!(meta.records[ACTIVE_KEY], "");
    assert_eq!(meta.records[SAVED_PACKS_RECORD_KEY], all);
    let again = AuthorityService::open(cfg)?;
    assert!(again.requirements().required.is_empty());
    assert_eq!(again.dormant_packs(), ["combat", "farm"]);
    Ok(())
}

#[test]
fn mandatory_selection_and_keep_dormant_survive_runtime_checkpoint() -> Result<()> {
    use mw_pack_host::ACTIVE_KEY;
    use mw_save::StateStore;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(dir, Some("combat@0.2.0,farm@0.2.0"))?;
    {
        let mut store = DirStore::open(dir, &Registry::new())?;
        store.write_state("farm_plots", b"saved field")?;
        store.flush()?;
    }
    let mut cfg = AuthorityConfig::from_saved(dir, grants());
    cfg.packs.retain(|m| m.id != "farm");
    let err = AuthorityService::open(cfg.clone())
        .err()
        .expect("缺少原来启用的包");
    assert!(err.to_string().contains("farm"));
    cfg.missing_pack_policy = MissingPackPolicy::KeepDormant;
    let reduced = AuthorityService::open(cfg)?;
    assert_eq!(reduced.requirements().ordered_ids(), ["combat"]);
    assert_eq!(reduced.dormant_packs(), ["farm"]);
    reduced.save_at_boundary(dir)?;
    drop(reduced);
    let meta = mw_save::read_world_meta(dir)?;
    assert_eq!(meta.records[ACTIVE_KEY], "combat@0.2.0");
    assert_eq!(
        meta.records[SAVED_PACKS_RECORD_KEY],
        "combat@0.2.0,farm@0.2.0"
    );
    let mut store = DirStore::open_readonly(dir, &Registry::new())?;
    assert_eq!(store.read_state("farm_plots")?.unwrap(), b"saved field");
    for key in ["authority-sessions", "authority-server-cmds"] {
        assert!(store.read_state(key)?.is_some(), "存档缺少回执记录 {key}");
    }
    drop(store);
    let auto = AuthorityService::open(AuthorityConfig::from_saved(dir, grants()))?;
    assert_eq!(auto.requirements().ordered_ids(), ["combat"]);
    assert_eq!(auto.dormant_packs(), ["farm"]);
    drop(auto);
    let mut explicit = AuthorityConfig::new(dir, grants());
    explicit.packs = vec![test_manifest("combat", ENGINE_VERSION)];
    explicit.missing_pack_policy = MissingPackPolicy::Refuse;
    assert!(AuthorityService::open(explicit).is_err());
    Ok(())
}

#[test]
fn corrupt_and_future_global_history_are_checked_even_with_runtime_meta() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(dir, Some("farm@0.2.0"))?;
    let cfg = AuthorityConfig::from_saved(dir, grants());
    let host = AuthorityService::open(cfg.clone())?;
    host.save_at_boundary(dir)?;
    drop(host);
    for (raw, reason) in [
        ("farm@0.3.0", "farm"),
        ("farm@?", "invalid saved packs record"),
    ] {
        update(dir, |meta| {
            meta.records
                .insert(SAVED_PACKS_RECORD_KEY.into(), raw.into());
        })?;
        let err = AuthorityService::open(cfg.clone())
            .err()
            .expect("全局版本不可绕过");
        assert!(err.to_string().contains(reason), "{err}");
        assert_eq!(
            mw_save::read_world_meta(dir)?.records[SAVED_PACKS_RECORD_KEY],
            raw
        );
    }
    Ok(())
}

#[test]
fn runtime_history_cannot_be_downgraded_by_an_older_global_record() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(dir, None)?;
    let mut cfg = AuthorityConfig::new(dir, grants());
    cfg.packs = vec![test_manifest("farm", SemVer::new(0, 3, 0))];
    let host = AuthorityService::open(cfg)?;
    host.save_at_boundary(dir)?;
    drop(host);
    update(dir, |meta| {
        meta.records.remove(mw_pack_host::ACTIVE_KEY);
        meta.records.remove(SAVED_PACKS_RECORD_KEY);
    })?;
    for older in [false, true] {
        if older {
            update(dir, |meta| {
                meta.records
                    .insert(SAVED_PACKS_RECORD_KEY.into(), "farm@0.2.0".into());
            })?;
        }
        let err = AuthorityService::open(AuthorityConfig::from_saved(dir, grants()))
            .err()
            .expect("运行时版本不可降级");
        assert!(err.to_string().contains("farm"), "{err}");
    }
    Ok(())
}

#[test]
fn auto_mode_never_advertises_incomplete_factory_or_vault_combinations() -> Result<()> {
    for raw in ["vault@0.2.0", "machine@0.2.0,power@0.2.0"] {
        let tmp = tempfile::tempdir()?;
        make_save(tmp.path(), Some(raw))?;
        let err = AuthorityService::open(AuthorityConfig::from_saved(tmp.path(), grants()))
            .err()
            .expect("客户端不能装配这些内容");
        assert!(err.to_string().contains("工厂"), "{err}");
    }
    Ok(())
}
