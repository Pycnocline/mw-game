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
