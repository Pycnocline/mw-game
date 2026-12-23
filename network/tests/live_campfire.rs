//! 联机的火焰认矿：矿石或泥土撒进篝火，火按矿变色，过几秒变回来。

use anyhow::{anyhow, ensure, Context, Result};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::time::Duration;

const TICKET: [u8; 32] = [54; 32];
const FIRE: [i32; 3] = [1, 1, 0];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);

fn blocks() -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:ore_iron"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    mw_sandbox::campfire::register_campfire_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    Ok(blocks)
}

async fn toss(c: &LiveClient, op: u64, item: &str) -> Result<()> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let want = items.id(item).context("item")?;
    let slot = inv
        .inv
        .slots()
        .iter()
        .position(|s| s.is_some_and(|s| s.item == want))
        .context("not carried")?;
    let pick = AuthorityCommand::Inv {
        kind: 3,
        slot: u16::try_from(slot)?,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &pick)
        .await
        .context("pick")?;
    let cmd = AuthorityCommand::Use {
        pos: FIRE,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op + 1), &cmd)
        .await
        .context("use")?;
    Ok(())
}

/// 等到篝火那一格变成 `name`，最多等十二秒。
async fn burns(c: &LiveClient, op: &mut u64, name: &str) -> Result<()> {
    let reg = blocks()?;
    let want = reg.lookup(name).context("block")?;
    for _ in 0..60 {
        *op += 1;
        let (_, _, view) = c
            .fetch_scene(Mode::Tcp, OpId(*op), HOME, None, &reg, None)
            .await?;
        let [x, y, z] = FIRE.map(|v| v as u8);
        if view.scene().chunk.get(LocalPos::new(x, y, z)) == want {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(anyhow!("fire never became {name}"))
}

#[tokio::test]
async fn ore_and_soil_colour_the_fire_for_a_while() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = blocks()?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 11,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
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
    put([3, 0, 0], "base:ore_iron");
    put(FIRE, "base:campfire");
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    auth.spawn_ticker(Duration::from_millis(50));

    c.submit_server_command(Mode::Tcp, OpId(1), "/give iron_ore 1")
        .await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give dirt 2")
        .await?;
    let mut op = 100;
    toss(&c, 3, "iron_ore").await?;
    burns(&c, &mut op, "base:campfire_iron").await?;
    burns(&c, &mut op, "base:campfire").await?;
    toss(&c, 5, "dirt").await?;
    burns(&c, &mut op, "base:campfire_iron").await?;

    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 16).await?;
    let said: Vec<&str> = chat.messages.iter().map(|m| m.text.as_str()).collect();
    ensure!(
        said.iter().any(|t| t.contains("这是铁")) && said.iter().any(|t| t.contains("下面有铁")),
        "notes: {said:?}"
    );
    // 泥土用掉一个，矿石还在。
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    for (item, left) in [("dirt", 1), ("iron_ore", 1)] {
        assert_eq!(inv.inv.count(items.id(item).context("item")?), left);
    }
    Ok(())
}
