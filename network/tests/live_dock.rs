//! 联机的 `/dock`：列出停靠点；没通电时生存身份去不了。

#[allow(dead_code)]
mod voyage_support;

use anyhow::{Context, Result};
use mw_network::{
    authority::{AuthorityConfig, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::OpId;
use voyage_support::{grants, join, make_save, TICKET};

#[tokio::test]
async fn dock_lists_nothing_without_a_megastructure() -> Result<()> {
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

    join(&c).await.context("join")?;
    let (_, listed) = c
        .submit_server_command(Mode::Tcp, OpId(1), "/dock")
        .await
        .context("list")?;
    assert_eq!(listed.message, "没有停靠点。");
    assert!(c
        .submit_server_command(Mode::Tcp, OpId(2), "/dock 1")
        .await
        .is_err());
    Ok(())
}
