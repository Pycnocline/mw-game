//! 联机的遗迹指南针：种子只在服务端，方位由它用聊天栏告诉本人。

use anyhow::Result;
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, Registry, CHUNK_SIZE};

const TICKET: [u8; 32] = [53; 32];

#[tokio::test]
async fn a_held_ruin_compass_answers_in_chat() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = create_world(&dir, 11)?.map(|v| v as i32);
    let [x, y, z] = spawn.map(|v| v.div_euclid(CHUNK_SIZE));
    // 授权的区块要已经在存档里。
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(ChunkPos::new(x, y, z), &Chunk::default());
    store.flush()?;
    drop(store);

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(x, y, z))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    // 空背包里发的第一件东西落在快捷栏第一格，正是手上。
    c.submit_server_command(Mode::Tcp, OpId(1), "/give ruin_compass 1")
        .await?;
    let cmd = AuthorityCommand::Use {
        pos: spawn,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(2), &cmd).await?;
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 64).await?;
    assert!(chat.messages.iter().any(|m| m.text.contains("指南针")));
    Ok(())
}
