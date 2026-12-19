//! 实时权威服务端测试共用的存档与授权表。
use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::authority::{hash_ticket, AuthorityGrants};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

pub const TICKET: [u8; 32] = [73; 32];
pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);

pub fn create_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        records: [(
            "items.names".into(),
            "base:copper,base:iron,base:wood".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.put(POS, &chunk);
    store.flush()?;

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    Ok(blocks)
}

pub fn make_grants() -> Result<AuthorityGrants> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    Ok(grants)
}
