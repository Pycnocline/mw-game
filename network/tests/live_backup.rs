//! 运行中备份：拷到空目录能直接开服，读回备份时刻的玩家，两种玩家后端都一样。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::{create_save, POS};

const TICKET: [u8; 32] = [45; 32];

struct Running {
    auth: std::sync::Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<Result<()>>,
}

async fn start(home: &Path, save_dir: &Path) -> Result<Running> {
    let id = Identity::load_or_create(&home.join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, POS)?;
    grants.grant_commands(PlayerId(9), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(save_dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(server.run());
    Ok(Running {
        auth,
        client,
        handle,
    })
}

async fn select(run: &Running, op: u64, slot: u16) -> Result<()> {
    let rev = run.client.fetch_inventory(Mode::Quic).await?.1.revision;
    let cmd = AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: rev,
    };
    run.client
        .submit_command(Mode::Quic, OpId(op), &cmd)
        .await?;
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

async fn round_trip(database: bool) -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    if database {
        #[cfg(feature = "player-db")]
        mw_network::authority::enable_player_db(&save_dir)?;
    }
    let live = start(home.path(), &save_dir).await?;
    select(&live, 1, 3).await?;
    let name = live.auth.backup(&save_dir, 1, 0)?;
    select(&live, 2, 5).await?;
    live.auth.save_at_boundary(&save_dir)?;
    live.handle.abort();

    let restored = home.path().join("restored");
    copy_tree(&save_dir.join("backups").join(name), &restored)?;
    let again = start(home.path(), &restored).await?;
    let inv = again.client.fetch_inventory(Mode::Quic).await?.1;
    assert_eq!(
        mw_player_store::decode_inv(&mw_sandbox::builtin().unwrap().0, &inv.data)?.selected,
        3,
        "database={database}"
    );
    again.handle.abort();
    Ok(())
}

#[tokio::test]
async fn running_backup_restores_into_an_empty_directory() -> Result<()> {
    round_trip(false).await?;
    if cfg!(feature = "player-db") {
        round_trip(true).await?;
    }
    Ok(())
}
