//! 服务端装载到挑中的区块列时，在草地上放一群野生牲畜并随生物域落盘。

use crate::refs::active_count;
use crate::rig::{POS, TICKET};
use anyhow::Result;
use mw_mod_husbandry::herd_species;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, Registry};

#[tokio::test]
async fn loaded_meadow_gets_one_herd() -> Result<()> {
    let seed = (0..10_000i64)
        .find(|&s| herd_species(s as u64, POS.x, POS.z).is_some())
        .expect("some seed has a herd at the origin column");
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:grass", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    drop(store);
    mw_mod_husbandry::host::ensure_blocks(&mut blocks).unwrap();
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.packs = vec![mw_mod_husbandry::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    for _ in 0..3 {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    let mut store = DirStore::open_readonly(&dir, &blocks)?;
    assert_eq!(active_count(&mut store)?, 2);
    Ok(())
}
