//! 联机缝纫台：放布、按页面按钮缝外套、从出货盘取回。

use anyhow::{anyhow, Context, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_packs::BlockStage;
use mw_runtime::{resolve_packs, ModuleSet, WorldConfig, ENGINE_VERSION};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::{give, POS};

const TICKET: [u8; 32] = [55; 32];
/// 放缝纫台的空位。
const AT: [i32; 3] = [1, 1, 0];

/// 带全部内置包方块的存档，缝纫台放在 `AT`。
fn make_save(dir: &Path) -> Result<()> {
    let plan = resolve_packs(ENGINE_VERSION, &mw_packs::builtin().manifests())
        .map_err(|e| anyhow!("{e:?}"))?;
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    for stage in [
        BlockStage::Foundation,
        BlockStage::Structures,
        BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    let table = blocks.lookup("base:sewing_table").context("table")?;
    chunk.set(LocalPos::new(AT[0] as u8, AT[1] as u8, AT[2] as u8), table);
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .map_err(|e| anyhow!("{e:?}"))?
        .save(&mut store)
        .map_err(|e| anyhow!("{e:?}"))?;
    store.flush()?;
    Ok(())
}

/// 和开服时一样的物品表：基础物品、全部内置包，再接各包的后置物品。
fn items() -> Result<ItemRegistry> {
    let plan = resolve_packs(ENGINE_VERSION, &mw_packs::builtin().manifests())
        .map_err(|e| anyhow!("{e:?}"))?;
    let base = || -> Result<Catalog> {
        let mut catalog = Catalog::default();
        mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
        mw_packs::builtin()
            .append_items(&plan, &mut catalog)
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(catalog)
    };
    let known = base()?.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut catalog = base()?;
    mw_packs::builtin()
        .append_late_items(&plan, &mut catalog, &known)
        .map_err(|e| anyhow!("{e:?}"))?;
    mw_voyage::blocks::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    let (items, recipes) = catalog.build().map_err(|e| anyhow!("{e:?}"))?;
    // 开服的物品表里矿晶粉碎配方也在。
    assert!(format!("{recipes:?}").contains("shardm_crush_ore_cluster_iron"));
    Ok(items)
}

#[tokio::test]
async fn a_jacket_is_sewn_at_the_table_and_taken_back() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut config = AuthorityConfig::new(&dir, grants);
    config.packs = mw_packs::builtin().manifests();
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    eprintln!("cloth id {:?}", items()?.id("cloth"));
    give(&c, 1, "cloth", 8).await.context("cloth")?;
    c.fetch_spawn(Mode::Tcp).await?;
    for _ in 0..2 {
        auth.tick()?;
    }
    for (op, kind, item, count) in [
        (2, 0, "cloth", 8),
        (3, 6, "site:sew_jacket", 1),
        (4, 2, "work_jacket_t1", 1),
    ] {
        let cmd = AuthorityCommand::Factory {
            pos: AT,
            kind,
            item: item.into(),
            count,
            expect_rev: 0,
        };
        c.submit_command(Mode::Tcp, OpId(op), &cmd)
            .await
            .with_context(|| item.to_owned())?;
        auth.tick()?;
    }

    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    assert_eq!(inv.inv.count(items.id("cloth").context("cloth")?), 0);
    assert_eq!(
        inv.inv.count(items.id("work_jacket_t1").context("jacket")?),
        1
    );
    Ok(())
}
