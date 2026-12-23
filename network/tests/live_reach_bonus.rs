//! 联机佩戴加距离饰品后，生活动作（开门）与权威交互钩子（封存宝箱）在 6.5m 放行，
//! 未佩戴或超出加成范围（7.5m）时拒绝。

use anyhow::{anyhow, Context, Result};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandOutcome, CommandPerm, LiveClient, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_sandbox::doors::*;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

const TICKET: [u8; 32] = [71; 32];
const CHARM_SLOT: u16 = 5;
const TRINKET_SECTION: u16 = 6;
/// 出生点 `(0.5, y, 0.5)`（`y ∈ {0.0, 1.0}`）到 `[7, 1, 0]` / `[7, 2, 0]` 最近点距离为 6.5m。
const DOOR_EXTENDED: [i32; 3] = [7, 1, 0];
const DOOR_TOO_FAR: [i32; 3] = [8, 1, 0];
/// 出生点到 `[0, 2, 7]` 最近点距离约 6.5m；`[0, 2, 8]` 至少 7.5m。
const CHEST_EXTENDED: [i32; 3] = [0, 2, 7];
const CHEST_TOO_FAR: [i32; 3] = [0, 2, 8];

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:chest", mw_ruins::CHEST_BLOCK] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    register_door_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 17,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [i32; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    for door in [DOOR_EXTENDED, DOOR_TOO_FAR] {
        put(door, WOODEN_DOOR_LOWER_CLOSED);
        put([door[0], door[1] + 1, door[2]], WOODEN_DOOR_UPPER_CLOSED);
    }
    for chest in [CHEST_EXTENDED, CHEST_TOO_FAR] {
        put(chest, mw_ruins::CHEST_BLOCK);
    }
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;
    Ok(blocks)
}

async fn find_slot(client: &LiveClient, reg: &mw_items::ItemRegistry, item: &str) -> Result<u16> {
    let (_, snap) = client.fetch_inventory(Mode::Tcp).await?;
    let inv = mw_player_store::decode_inv(reg, &snap.data)?;
    let id = reg.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    inv.inv
        .slots()
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.item == id))
        .map(|s| s as u16)
        .ok_or_else(|| anyhow!("missing {item}"))
}

fn use_cmd(pos: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

fn door_cmd(lower: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Door {
        lower,
        expect_chunk_rev: 0,
    }
}

#[tokio::test]
async fn live_door_and_sealed_chest_honor_reach_charm() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(0, 0, 0))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    catalog
        .append(
            r#"{"items":[{"key":"charm_reach","name":"远伸护符","category":"other","max_stack":1}]}"#,
            r#"{"recipes":[]}"#,
        )
        .map_err(|e| anyhow!("{e:?}"))?;
    let (items, _) = catalog.build().map_err(|e| anyhow!("{e:?}"))?;
    let items = std::sync::Arc::new(items);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.items = Some(items.clone());
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());

    // 未佩戴护符：6.5m 外的门与封存宝箱均应拒绝。
    let d_ext = door_cmd(DOOR_EXTENDED);
    assert!(c.submit_command(Mode::Tcp, OpId(1), &d_ext).await.is_err());
    assert_eq!(
        c.query_command(Mode::Tcp, OpId(1), &d_ext).await?,
        CommandOutcome::NotExecuted
    );
    let ch_ext = use_cmd(CHEST_EXTENDED);
    assert!(c.submit_command(Mode::Tcp, OpId(2), &ch_ext).await.is_err());
    assert_eq!(
        c.query_command(Mode::Tcp, OpId(2), &ch_ext).await?,
        CommandOutcome::NotExecuted
    );

    // 发放并佩戴远伸护符（饰品槽 5）。
    c.submit_server_command(Mode::Tcp, OpId(3), "/give charm_reach 1")
        .await
        .context("give charm_reach")?;
    let slot = find_slot(&c, &items, "charm_reach").await?;
    let pick = AuthorityCommand::Inv {
        kind: 0,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(4), &pick)
        .await
        .context("pick charm_reach")?;
    let wear = AuthorityCommand::Inv {
        kind: 4,
        slot: CHARM_SLOT,
        slot2: TRINKET_SECTION,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(5), &wear)
        .await
        .context("wear charm_reach")?;

    // 佩戴后：6.5m 放行。
    c.submit_command(Mode::Tcp, OpId(6), &d_ext)
        .await
        .context("door extended")?;
    c.submit_command(Mode::Tcp, OpId(7), &ch_ext)
        .await
        .context("chest extended")?;
    let (_, opened) = c.fetch_container(Mode::Tcp, CHEST_EXTENDED).await?;
    assert!(opened.data.is_some(), "佩戴护符后应撬开 6.5m 封存宝箱");

    // 7.5m 仍超出加成后的 7.0m 范围，继续拒绝。
    let d_far = door_cmd(DOOR_TOO_FAR);
    assert!(c.submit_command(Mode::Tcp, OpId(8), &d_far).await.is_err());
    let ch_far = use_cmd(CHEST_TOO_FAR);
    assert!(c.submit_command(Mode::Tcp, OpId(9), &ch_far).await.is_err());

    auth.save_at_boundary(&dir)?;
    let mut store = DirStore::open_readonly(&dir, &blocks)?;
    let chunk = ChunkStore::get(&mut store, ChunkPos::new(0, 0, 0))?.expect("chunk");
    let at = |p: [i32; 3]| {
        let id = chunk.get(LocalPos::new(p[0] as u8, p[1] as u8, p[2] as u8));
        blocks.def(id).expect("def").name.clone()
    };
    assert_eq!(at(DOOR_EXTENDED), WOODEN_DOOR_LOWER_OPEN);
    assert_eq!(at(DOOR_TOO_FAR), WOODEN_DOOR_LOWER_CLOSED);
    assert_eq!(at(CHEST_EXTENDED), "base:chest");
    assert_eq!(at(CHEST_TOO_FAR), mw_ruins::CHEST_BLOCK);

    task.abort();
    Ok(())
}
