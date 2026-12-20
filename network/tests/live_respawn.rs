//! 服务端重生：死后回到绑定且仍在的床边，床没了回出生点，体征复原，活着时被拒，同号重放回原回执，
//! 崩溃后不重做。期望值按规则手推：床顶中心 (x+0.5, y+1, z+0.5)，出生点站在 (0,0,0) 石块上即 (0.5, 1, 0.5)。

use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt, LiveClient, PlayerMove},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::life::{grants, make_save, start_with, BED};

const BED_TOP: [f32; 3] = [1.5, 2.0, 2.5];
const SPAWN: [f32; 3] = [0.5, 1.0, 0.5];

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |_| ()).await?.0)
}

/// 入场并报到出生点，之后才算在线。
async fn join(c: &LiveClient) -> Result<()> {
    let (_, open) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let first = PlayerMove {
        lease: open.lease,
        sequence: 1,
        pose: Some(open.pose),
    };
    c.update_presence(Mode::Tcp, first).await?;
    Ok(())
}

async fn cmd(c: &LiveClient, op: u64, cmd: AuthorityCommand) -> Result<CommandReceipt> {
    Ok(c.submit_command(Mode::Tcp, OpId(op), &cmd).await?.1)
}

async fn kill(c: &LiveClient, op: u64) -> Result<String> {
    Ok(c.submit_server_command(Mode::Tcp, OpId(op), "/kill")
        .await?
        .1
        .message)
}

async fn feet(c: &LiveClient) -> Result<[f32; 3]> {
    Ok(c.fetch_spawn(Mode::Tcp).await?.feet)
}

#[tokio::test]
async fn a_dead_player_respawns_at_the_bound_bed_with_full_vitals() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;
    join(c).await?;
    cmd(c, 1, AuthorityCommand::Sleep { bed: BED }).await?;
    assert_eq!(feet(c).await?, SPAWN);

    // 活着不能重生，被拒后位置不动。
    assert!(cmd(c, 2, AuthorityCommand::Respawn).await.is_err());
    assert_eq!(feet(c).await?, SPAWN);

    assert!(kill(c, 3).await?.starts_with("killed, death 1"));
    assert_eq!(c.fetch_death(Mode::Tcp, 0).await?.1.seq, 1);
    let receipt = cmd(c, 4, AuthorityCommand::Respawn).await?;
    assert_eq!(feet(c).await?, BED_TOP);
    // 重生后通知不再发出；同号重放回原回执且不再移动。
    assert_eq!(c.fetch_death(Mode::Tcp, 0).await?.1.seq, 0);
    assert_eq!(cmd(c, 4, AuthorityCommand::Respawn).await?, receipt);
    // 新操作号：已经活着，被拒。
    assert!(cmd(c, 5, AuthorityCommand::Respawn).await.is_err());
    // 体征复原为满生命：再被 /kill 照样判死，序号接着加一。
    assert!(kill(c, 6).await?.starts_with("killed, death 2"));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_missing_bed_sends_the_player_to_the_spawn_point() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;
    join(c).await?;
    cmd(c, 1, AuthorityCommand::Sleep { bed: BED }).await?;
    let broke = AuthorityCommand::Break {
        pos: BED,
        face: 2,
        expect_chunk_rev: 0,
    };
    cmd(c, 2, broke).await?;
    kill(c, 3).await?;
    cmd(c, 4, AuthorityCommand::Respawn).await?;
    assert_eq!(feet(c).await?, SPAWN);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn without_a_bed_the_player_respawns_at_spawn_and_a_crash_does_not_redo_it() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    join(&u.client).await?;
    kill(&u.client, 1).await?;
    let receipt = cmd(&u.client, 2, AuthorityCommand::Respawn).await?;
    assert_eq!(feet(&u.client).await?, SPAWN);
    crash(u).await;

    let u = up(&dir, &id).await?;
    assert_eq!(cmd(&u.client, 2, AuthorityCommand::Respawn).await?, receipt);
    assert_eq!(
        u.client.fetch_death(Mode::Tcp, 0).await?.1.seq,
        0,
        "仍是活的"
    );
    u.handle.abort();
    Ok(())
}
