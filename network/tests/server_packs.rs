//! 按存档开服与新开世界时，服务端正确启用并持久化领地包（`claims`）。

use anyhow::Result;
use mw_network::authority::{
    create_world, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};

fn single_grant() -> AuthorityGrants {
    let mut grants = AuthorityGrants::new();
    grants
        .grant(
            hash_ticket(&[9; 32]),
            PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    grants
}

/// 存档记录着领地包时，开服照常装配并要求客户端一并装配。
#[test]
fn a_world_recording_claims_requires_it_from_clients() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut meta = WorldMeta::default();
    for key in ["packs.active", mw_runtime::SAVED_PACKS_RECORD_KEY] {
        meta.records
            .insert(key.into(), "claims@0.2.0,waypoints@0.2.0".into());
    }
    let mut store = DirStore::create(tmp.path().to_path_buf(), &reg, meta)?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    drop(store);

    let auth = AuthorityService::open(AuthorityConfig::from_saved(tmp.path(), single_grant()))?;
    assert_eq!(auth.requirements().ordered_ids(), ["claims", "waypoints"]);
    Ok(())
}

/// 服务端新世界默认启用领地包，重启开服后继续保留并要求客户端装配。
#[test]
fn new_world_enables_claims_and_keeps_it_across_reopen() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    create_world(tmp.path(), 7)?;
    let meta = mw_save::read_world_meta(tmp.path())?;
    let active = mw_runtime::SavedPacks::decode_text(&meta.records["packs.active"])
        .map_err(|e| anyhow::anyhow!(e))?;
    assert_eq!(
        active.version_of("claims"),
        Some(mw_runtime::ENGINE_VERSION)
    );

    let mut store = DirStore::open(tmp.path(), &Registry::new())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    drop(store);

    let auth = AuthorityService::open(AuthorityConfig::from_saved(tmp.path(), single_grant()))?;
    assert!(auth.requirements().ordered_ids().contains(&"claims"));
    auth.save_at_boundary(tmp.path())?;
    drop(auth);

    let reopened = AuthorityService::open(AuthorityConfig::from_saved(tmp.path(), single_grant()))?;
    assert!(reopened.requirements().ordered_ids().contains(&"claims"));
    Ok(())
}
