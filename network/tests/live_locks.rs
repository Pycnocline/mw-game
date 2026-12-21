//! 同一箱子两个会话。每次开窗和操作都重新校验，撤销不依赖客户端关窗。

use anyhow::Result;
use mw_actions::base::locks::{GRANT_PLAYER, REVOKE_PLAYER};
use mw_mod_containers::{Access, Locks, LOCKS_STATE};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::{OpId, PlayerId};

#[allow(dead_code)]
mod support;
use support::chests::{make_save, seeded, CHEST};
use support::POS;

#[tokio::test]
async fn revoke_does_not_depend_on_the_remote_window_closing() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let mut locks = Locks::default();
    let mut access = Access::placed(7);
    assert!(access.install(7, true));
    locks.set(CHEST, Some(access.into()));
    {
        let mut store = DirStore::open(&dir, &blocks)?;
        store.begin_batch();
        store.write_state(LOCKS_STATE, &locks.encode().unwrap())?;
        store.flush()?;
    }
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for n in [7, 8] {
        grants.grant(hash_ticket(&[n as u8; 32]), PlayerId(n), 1, POS)?;
    }
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let client = |n| {
        LiveClient::new(
            server.local_addr(),
            Trust::Pinned(id.fingerprint()),
            [n; 32],
        )
    };
    let (owner, guest) = (client(7), client(8));
    tokio::spawn(server.run());
    let cmd = |kind, count| AuthorityCommand::Container {
        pos: CHEST,
        kind,
        slot: 0,
        count,
        expect_rev: 0,
    };
    let owner_data = owner
        .fetch_container(Mode::Tcp, CHEST)
        .await?
        .1
        .data
        .unwrap();
    assert_eq!(Access::window(&owner_data).unwrap().0.unwrap().owner(), 7);
    assert!(guest.fetch_container(Mode::Tcp, CHEST).await.is_err());
    owner
        .submit_command(Mode::Tcp, OpId(1), &cmd(GRANT_PLAYER, 8))
        .await?;
    let opened = guest
        .fetch_container(Mode::Quic, CHEST)
        .await?
        .1
        .data
        .unwrap();
    assert!(Access::window(&opened).unwrap().0.is_none());
    guest.submit_command(Mode::Tcp, OpId(1), &cmd(0, 1)).await?;
    owner
        .submit_command(Mode::Tcp, OpId(2), &cmd(REVOKE_PLAYER, 8))
        .await?;
    assert!(guest
        .submit_command(Mode::Tcp, OpId(2), &cmd(0, 1))
        .await
        .is_err());
    assert!(guest
        .submit_command(Mode::Tcp, OpId(3), &cmd(1, 1))
        .await
        .is_err());
    assert!(guest.fetch_container(Mode::Tcp, CHEST).await.is_err());
    let last = owner
        .fetch_container(Mode::Tcp, CHEST)
        .await?
        .1
        .data
        .unwrap();
    assert_eq!(
        Access::window(&last).unwrap().0.unwrap().players(),
        &[] as &[u32]
    );
    Ok(())
}
