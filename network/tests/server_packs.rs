//! 按存档开服时，要求客户端的玩法包清单里不能有客户端装配不出来的包。

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};

/// 上一版新建的世界记着领地包：照样开得起来，但不向客户端要它。
#[test]
fn a_world_recording_claims_does_not_require_it_from_clients() -> Result<()> {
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

    let mut grants = AuthorityGrants::new();
    grants
        .grant(
            hash_ticket(&[9; 32]),
            PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    let auth = AuthorityService::open(AuthorityConfig::from_saved(tmp.path(), grants))?;
    assert_eq!(auth.requirements().ordered_ids(), ["waypoints"]);
    Ok(())
}
