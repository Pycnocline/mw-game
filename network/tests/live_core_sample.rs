//! 联机取芯：手持取芯钻右键矿根，服务端把同级区域样本记进背包。

use anyhow::{anyhow, Result};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};

const TICKET: [u8; 32] = [53; 32];
const ROOT: [i32; 3] = [2, 1, 1];

#[tokio::test]
async fn a_core_drill_on_an_ore_root_yields_samples() -> Result<()> {
    let packs: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| {
            [
                "blocks",
                "endgame",
                "fluidfield",
                "logistics",
                "machine",
                "magic",
                "power",
                "structure",
            ]
            .contains(&m.id)
        })
        .collect();
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:ore_root_0"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let plan = mw_runtime::PackPlan {
        ordered: packs.clone(),
    };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let stone = blocks.lookup("base:stone").expect("stone");
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    let root = blocks.lookup("base:ore_root_0").expect("root");
    chunk.set(LocalPos::new(2, 1, 1), root);
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(mw_runtime::WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(0, 0, 0))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.packs = packs;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    c.submit_server_command(Mode::Tcp, OpId(1), "/give core_drill_t3 1")
        .await?;
    let cmd = AuthorityCommand::Use {
        pos: ROOT,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(2), &cmd).await?;
    // 背包快照按物品键编码；客户端的厂内物品表这里用不上，直接找键名。
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let has = |key: &str| snap.data.windows(key.len()).any(|w| w == key.as_bytes());
    assert!(has("region_sample_t3"), "背包里应有样本");
    Ok(())
}
