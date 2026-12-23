//! 联机的舀水倒水：空桶舀起源方块，满桶倒回世界，由服务端裁决。

use anyhow::{anyhow, Result};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};

const TICKET: [u8; 32] = [52; 32];
const WATER: [i32; 3] = [0, 0, 2];

async fn use_block(c: &LiveClient, op: u64, pos: [i32; 3]) -> Result<()> {
    let cmd = AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

async fn select(c: &LiveClient, op: u64, item: &str) -> Result<()> {
    let (slot, _) = held(c, item).await?;
    let cmd = AuthorityCommand::Inv {
        kind: 3,
        slot: slot.ok_or_else(|| anyhow!("{item} missing"))?,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

#[tokio::test]
async fn a_bucket_scoops_a_source_and_pours_it_elsewhere() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:water"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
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
    put(WATER, "base:water");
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

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(0, 0, 0))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    c.submit_server_command(Mode::Tcp, OpId(1), "/give bucket 2")
        .await?;
    select(&c, 2, "bucket").await?;
    use_block(&c, 3, WATER).await?;
    assert_eq!(held(&c, "bucket").await?.1, 1);
    assert_eq!(held(&c, "bucket_water").await?.1, 1);
    // 水源已经舀走，同一格再舀一次被拒。
    assert!(use_block(&c, 4, WATER).await.is_err());

    select(&c, 5, "bucket_water").await?;
    let (full, _) = held(&c, "bucket_water").await?;
    // 倒在石头上面（面 2 是 +y）。
    use_block(&c, 6, [3, 0, 2]).await?;
    assert_eq!(held(&c, "bucket_water").await?.1, 0);
    assert_eq!(held(&c, "bucket").await?.1, 2);
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let empty = reg.id("bucket");
    // 手里只有一个满桶时，倒完的空桶留在原格。
    let slot = usize::from(full.ok_or_else(|| anyhow!("full"))?);
    assert_eq!(inv.inv.slots()[slot].as_ref().map(|s| s.item), empty);
    // 倒出来的水源能再舀回来。
    use_block(&c, 7, [3, 1, 2]).await?;
    assert_eq!(held(&c, "bucket_water").await?.1, 1);

    // 背包塞满、手里叠着两个空桶时，舀出来的满桶掉在脚边。
    select(&c, 8, "bucket_water").await?;
    use_block(&c, 9, [3, 0, 2]).await?;
    // 两个空桶分在两格，再给一个叠到前一格上。
    c.submit_server_command(Mode::Tcp, OpId(14), "/give bucket 1")
        .await?;
    select(&c, 10, "bucket").await?;
    let free = inventory(&c)
        .await?
        .inv
        .slots()
        .iter()
        .filter(|s| s.is_none())
        .count();
    let fill = format!("/give stone {}", free * 64);
    c.submit_server_command(Mode::Tcp, OpId(11), &fill).await?;
    use_block(&c, 12, [3, 1, 2]).await?;
    assert_eq!(held(&c, "bucket").await?.1, 2);
    assert_eq!(held(&c, "bucket_water").await?.1, 0);
    let (_, _, view) = c
        .fetch_scene(
            Mode::Tcp,
            OpId(13),
            ChunkPos::new(0, 0, 0),
            None,
            &blocks,
            None,
        )
        .await?;
    assert!(view.drops().any(|d| d.item == "base:bucket_water"));
    Ok(())
}

async fn inventory(c: &LiveClient) -> Result<mw_items::PlayerInv> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    Ok(mw_player_store::decode_inv(&reg, &snap.data)?)
}

async fn held(c: &LiveClient, item: &str) -> Result<(Option<u16>, u32)> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let slots = inv.inv.slots();
    let slot = slots
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.item == id));
    let total = slots
        .iter()
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum();
    Ok((slot.map(|s| s as u16), total))
}
