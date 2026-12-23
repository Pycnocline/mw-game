//! 服务端按存档记下的物品键表分配编号，存盘时原样接着记。

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};

/// 旧版本的表里有一样本版没有的物品排在最前：存盘后它仍占着原编号，新物品排在后面。
#[test]
fn server_keeps_the_saved_item_order() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut store = DirStore::create(tmp.path().to_path_buf(), &reg, WorldMeta::default())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.write_state(mw_items::ORDER_DOMAIN, b"base:gone_item")?;
    ChunkStore::flush(&mut store)?;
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
    let cfg = AuthorityConfig::new(tmp.path(), grants);
    let auth = AuthorityService::open(cfg)?;
    auth.save_at_boundary(tmp.path())?;

    let mut store = DirStore::open(tmp.path(), &reg)?;
    let bytes = store
        .read_state(mw_items::ORDER_DOMAIN)?
        .unwrap_or_default();
    let saved = mw_items::decode_order(&bytes).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    assert_eq!(saved.first().map(String::as_str), Some("base:gone_item"));
    assert!(saved.len() > 1, "本版的物品接在后面");
    Ok(())
}
