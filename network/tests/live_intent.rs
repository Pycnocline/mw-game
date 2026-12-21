//! 联机意图：客户端只发“登记背包第几格 / 解锁哪个研究”，谐谱由服务端推出。
//! 期望值按基础谐谱表手推：石料刚 4、玻璃铸 4 流 4、水雪流 7；基础谐研究要刚 4、流 4。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::give;
use support::life::find;

const TICKET: [u8; 32] = [61; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
fn plan_ids() -> Vec<mw_runtime::PackManifest> {
    mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| {
            [
                "machine",
                "logistics",
                "structure",
                "power",
                "fluidfield",
                "magic",
            ]
            .contains(&m.id)
        })
        .collect()
}

/// 带机器与魔法包的存档，方块表按装配计划注册。
fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let plan = mw_runtime::PackPlan {
        ordered: plan_ids(),
    };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    store.begin_batch();
    store.put(AT, &chunk);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

async fn start(dir: &Path, id: &Identity) -> Result<(LiveClient, tokio::task::JoinHandle<()>)> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, AT)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.packs = plan_ids();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok((client, handle))
}

async fn intent(client: &LiveClient, op: u64, verb: &str, arg: &str) -> bool {
    let cmd = AuthorityCommand::Intent {
        system: "base:research_store".into(),
        verb: verb.into(),
        arg: arg.into(),
    };
    client
        .submit_command(Mode::Tcp, OpId(op), &cmd)
        .await
        .is_ok()
}

#[tokio::test]
async fn research_is_registered_from_the_inventory_and_unlocked_on_the_server() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (client, handle) = start(&dir, &id).await?;
    give(&client, 1, "stone", 1).await?;
    give(&client, 2, "snow", 1).await?;
    let stone = find(&client, "stone").await?.0.expect("stone slot");
    let snow = find(&client, "snow").await?.0.expect("snow slot");

    // 样本不够：拒绝。空格子、自带数值的参数、别的系统都拒绝。
    assert!(!intent(&client, 3, "unlock", "base:research_essence_basic").await);
    assert!(!intent(&client, 4, "register", "30").await);
    assert!(!intent(&client, 5, "register", "0 rigid 999").await);
    assert!(intent(&client, 6, "register", &stone.to_string()).await);
    assert!(intent(&client, 7, "register", &snow.to_string()).await);
    // 刚 4 流 7 够基础谐研究；不消耗物品。
    assert!(intent(&client, 8, "unlock", "base:research_essence_basic").await);
    assert_eq!(find(&client, "stone").await?.1, 1);
    handle.abort();
    Ok(())
}

/// 谐谱表里的每个键都要是真实物品，否则玩家永远登记不到。
#[tokio::test]
async fn every_base_material_is_a_real_item() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (client, handle) = start(&dir, &id).await?;
    let mut unknown = Vec::new();
    for (op, item) in (1..).zip(mw_packs::base_material_items()) {
        let mut result = give(&client, op, item, 1).await;
        // 连发会撞上限流（server busy），稍等后用同一操作号重试。
        for _ in 0..50 {
            if !matches!(&result, Err(e) if format!("{e:#}").contains("busy")) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            result = give(&client, op, item, 1).await;
        }
        if result.is_err() {
            unknown.push(item);
        }
    }
    assert!(unknown.is_empty(), "{unknown:?}");
    handle.abort();
    Ok(())
}
