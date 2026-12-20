//! 背包同步查询：首次取回即入场，/give 与背包命令之后取回的修订与内容与服务端一致，双传输一致。

use anyhow::Result;
use mw_items::ItemRegistry;
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_store::decode_inv;
use mw_session::OpId;

#[allow(dead_code)]
mod support;
use support::{create_save, give, make_grants, TICKET};

fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

async fn count(client: &LiveClient, mode: Mode, item: &str) -> Result<(u64, u32)> {
    let (_, snap) = client.fetch_inventory(mode).await?;
    let reg = items();
    let inv = decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).unwrap();
    let n = inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum();
    Ok((snap.revision, n))
}

#[tokio::test]
async fn inventory_query_tracks_authoritative_state_over_both_transports() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, make_grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    // 从未发过命令也能取到空背包，并因此入场。
    let (rev0, none) = count(&client, Mode::Tcp, "stone")
        .await
        .map_err(|e| anyhow::anyhow!("first fetch: {e}"))?;
    assert_eq!(none, 0);
    give(&client, 1, "stone", 5)
        .await
        .map_err(|e| anyhow::anyhow!("give: {e}"))?;
    let (rev1, five) = count(&client, Mode::Quic, "stone").await?;
    assert_eq!(five, 5);
    assert!(rev1 > rev0, "发放后修订前进");
    // 背包命令用查询到的修订核对：用旧修订被拒，用新修订通过，内容随之变化。
    let pick = |expect_rev| AuthorityCommand::Inv {
        kind: 0,
        slot: 0,
        slot2: 0,
        button: 0,
        expect_rev,
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(10), &pick(rev0))
        .await
        .is_err());
    client
        .submit_command(Mode::Tcp, OpId(11), &pick(rev1))
        .await?;
    let (rev2, in_slot) = count(&client, Mode::Tcp, "stone").await?;
    assert_eq!(in_slot, 0, "点选把整堆拿到光标上");
    assert!(rev2 > rev1);
    let (_, snap) = client.fetch_inventory(Mode::Quic).await?;
    let cursor = decode_inv(&items(), &snap.data)?.cursor.held();
    assert_eq!(cursor.map(|s| s.count), Some(5));
    Ok(())
}

#[tokio::test]
async fn unknown_ticket_cannot_read_an_inventory() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, make_grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let stranger = LiveClient::new(
        server.local_addr(),
        Trust::Pinned(id.fingerprint()),
        [9; 32],
    );
    tokio::spawn(server.run());
    assert!(stranger.fetch_inventory(Mode::Tcp).await.is_err());
    Ok(())
}
