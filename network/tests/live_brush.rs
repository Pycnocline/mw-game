//! 联机笔刷：客户端发来落点和参数，服务端按笔刷改方块。

use anyhow::{Context, Result};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, Registry, CHUNK_SIZE};

const TICKET: [u8; 32] = [55; 32];

#[tokio::test]
async fn a_brush_edits_around_the_clicked_cell() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let at = create_world(&dir, 11)?.map(|v| v as i32);
    let [x, y, z] = at.map(|v| v.div_euclid(CHUNK_SIZE));
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(ChunkPos::new(x, y, z), &Chunk::default());
    store.flush()?;
    drop(store);

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(x, y, z))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Sculpt]);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    // 半径 1 不越出出生点所在的区块。
    let [ax, ay, az] = at.map(|v| v.div_euclid(CHUNK_SIZE) * CHUNK_SIZE + CHUNK_SIZE / 2);
    let line = format!("//brushat {ax} {ay} {az} sphere base:stone 1");
    let (_, receipt) = c
        .submit_server_command(Mode::Tcp, OpId(1), &line)
        .await
        .context("brush")?;
    assert!(
        receipt.message.contains("changed 19 "),
        "{}",
        receipt.message
    );
    let done = c
        .submit_server_command(
            Mode::Tcp,
            OpId(2),
            "//brushat 0 0 0 sphere base:stone 999999",
        )
        .await;
    assert!(done.is_err(), "超大笔刷应当拒绝");
    Ok(())
}
