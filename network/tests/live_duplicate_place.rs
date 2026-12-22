//! 联机服务端同格重复放置拒绝：`PlaceBlock` 与 `Use` 不扣料、不改方块，且 `Use` 不覆盖火把。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockId, BlockRegistry, Chunk, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::{give, stored_count, POS};

const TICKET: [u8; 32] = [51; 32];

fn make_save(dir: &Path) -> Result<(Registry, BlockId, BlockId, BlockId)> {
    let mut blocks = Registry::new();
    let palette = mw_worldgen::Palette::register(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    mw_sandbox::blocks::register_basic_blocks(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    let stone = palette.stone;
    let lavender = blocks
        .lookup("base:lavender")
        .ok_or_else(|| anyhow::anyhow!("missing base:lavender"))?;
    let torch = blocks
        .lookup("base:torch_floor")
        .ok_or_else(|| anyhow::anyhow!("missing base:torch_floor"))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), stone);
    chunk.set(LocalPos::new(1, 0, 0), stone);
    chunk.set(LocalPos::new(1, 1, 0), lavender);
    chunk.set(LocalPos::new(2, 0, 0), stone);
    chunk.set(LocalPos::new(2, 1, 0), torch);
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok((blocks, stone, lavender, torch))
}

#[tokio::test]
async fn server_rejects_duplicate_place_and_torch_overwrite_without_consuming() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (blocks, stone, lavender, torch) = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());

    give(&client, 1, "stone", 2).await?;
    // PlaceBlock 同格同方块拒绝且不扣料。
    let dup_place = AuthorityCommand::PlaceBlock {
        pos: [0, 0, 0],
        block: "base:stone".into(),
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(2), &dup_place)
        .await
        .is_err());
    auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 2);

    // Use 把石头放到火把格（非实心但不可替换）被拒且不扣料。
    let onto_torch = AuthorityCommand::Use {
        pos: [2, 0, 0],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(3), &onto_torch)
        .await
        .is_err());
    let (_, _, v) = client
        .fetch_scene(Mode::Tcp, OpId(100), POS, None, &blocks, None)
        .await?;
    assert_eq!(v.scene().chunk.get(LocalPos::new(2, 1, 0)), torch);
    auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 2);

    // Use 把石头放到紫穗花格（可替换且不同方块）成功并扣 1。
    let onto_lavender = AuthorityCommand::Use {
        pos: [1, 0, 0],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let (_, _) = client
        .submit_command(Mode::Tcp, OpId(4), &onto_lavender)
        .await?;
    let (_, _, v2) = client
        .fetch_scene(Mode::Tcp, OpId(101), POS, None, &blocks, None)
        .await?;
    assert_eq!(v2.scene().chunk.get(LocalPos::new(1, 1, 0)), stone);
    auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 1);
    assert_ne!(lavender, stone);

    // Use 对同格同方块（石头放石头）被拒且不扣料。
    let same_stone = AuthorityCommand::Use {
        pos: [1, 0, 0],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(5), &same_stone)
        .await
        .is_err());
    auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 1);

    task.abort();
    Ok(())
}
