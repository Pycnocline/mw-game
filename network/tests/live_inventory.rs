//! 背包槽位命令：服务端权威、幂等、过期修订被拒，双传输一致。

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

#[allow(dead_code)]
mod support;
use support::{create_save, stored_selected, POS};

const TICKET: [u8; 32] = [33; 32];

fn select(slot: u16, expect_rev: u64) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev,
    }
}

#[tokio::test]
async fn inventory_commands_are_authoritative_and_idempotent() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, POS)?;
    grants.grant_commands(PlayerId(9), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = LiveClient::new(addr, trust, TICKET);

    let (_, first) = client
        .submit_command(Mode::Quic, OpId(1), &select(3, 0))
        .await?;
    // 同号经另一条传输重放，得到同一回执，不再改动。
    let (_, again) = client
        .submit_command(Mode::Tcp, OpId(1), &select(3, 0))
        .await?;
    assert_eq!(again, first);

    // 过期修订、未知种类、越界槽位一律拒绝，且不改状态。
    assert!(client
        .submit_command(Mode::Quic, OpId(2), &select(4, first.revision + 7))
        .await
        .is_err());
    let bad_kind = AuthorityCommand::Inv {
        kind: 99,
        slot: 0,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(3), &bad_kind)
        .await
        .is_err());
    assert!(client
        .submit_command(Mode::Quic, OpId(4), &select(60_000, 0))
        .await
        .is_err());

    // 带正确修订的下一步生效，修订递增。
    let (_, next) = client
        .submit_command(Mode::Tcp, OpId(5), &select(5, first.revision))
        .await?;
    assert!(next.revision > first.revision);
    auth.save_at_boundary(&save_dir)?;
    assert_eq!(stored_selected(&save_dir, &blocks, 9)?, 5);

    // 没有票据的请求被拒。
    let stranger = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), [99; 32]);
    assert!(stranger
        .submit_command(Mode::Quic, OpId(1), &select(1, 0))
        .await
        .is_err());
    handle.abort();
    Ok(())
}
