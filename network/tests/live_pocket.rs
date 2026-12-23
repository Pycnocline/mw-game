//! 联机的试验地块：`/dim pocket` 过去，落在地板上。

#[allow(dead_code)]
mod voyage_support;

use anyhow::{Context, Result};
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use voyage_support::{join, make_save, TICKET};

/// 授权范围要盖到地块所在的区块（出生点在 (64, 64, 64)）。
fn grants() -> Result<AuthorityGrants> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("access.txt");
    let digest: String = hash_ticket(&TICKET)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    std::fs::write(
        &path,
        format!("revision 1\n{digest} 7 1 0 0 0\nregion 7 edit -1 0 -1 6 7 6\n"),
    )?;
    let mut g = AuthorityGrants::from_access_file(&path)?.1;
    g.track_position(PlayerId(7), [0.5, 1.0, 0.5]);
    g.grant_commands(PlayerId(7), [CommandPerm::Dim]);
    Ok(g)
}

#[tokio::test]
async fn dim_pocket_lands_on_the_plot_floor() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, false)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    join(&c).await.context("join home")?;
    c.submit_server_command(Mode::Tcp, OpId(1), "/dim pocket")
        .await
        .context("dim")?;
    let feet = join(&c).await.context("join pocket")?;
    // 格 (0,0) 的可用空间从 (32,64,32) 起，最底层是地板。
    assert!(
        (32.0..96.0).contains(&feet[0]) && (32.0..96.0).contains(&feet[2]),
        "{feet:?}"
    );
    assert!((feet[1] - 65.0).abs() < 0.5, "{feet:?}");
    Ok(())
}
