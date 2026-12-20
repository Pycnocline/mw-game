//! 两个独立加密连接验证拒绝不写入、命令去重与传送和环境的权威同步。
#[allow(dead_code)]
mod support;
use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient, PlayerMove,
        WildlifeClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::OpId;
use std::fmt::Write;
use support::{create_save, TICKET};

#[tokio::test]
async fn two_clients_chat_and_operators_write_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_save(&save)?;
    let mut access = String::from("revision 1\nallow 7 setblock,tp,time,weather\nallow 7 give\n");
    let ticket2 = [19; 32];
    for (id, ticket) in [(7, TICKET), (8, ticket2)] {
        for b in hash_ticket(&ticket) {
            write!(access, "{b:02x}")?;
        }
        writeln!(access, " {id} 1 0 0 0")?;
    }
    let path = home.path().join("access");
    std::fs::write(&path, access)?;
    let grants = AuthorityGrants::from_access_file(&path)?.1;
    let auth = AuthorityService::open(AuthorityConfig::new(save, grants))?;
    let identity = Identity::load_or_create(&home.path().join("id"))?;
    let s = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &identity)
        .await?
        .with_authority(auth.clone());
    let addr = s.local_addr();
    let task = tokio::spawn(s.run());
    let make = |t| LiveClient::new(addr, Trust::Pinned(identity.fingerprint()), t);
    let (a, b) = (make(TICKET), make(ticket2));
    assert!(b
        .submit_server_command(Mode::Tcp, OpId(1), "/time set night")
        .await
        .is_err());
    assert!(a
        .submit_server_command(Mode::Tcp, OpId(1), "/tp 5 4 5")
        .await
        .is_err());
    let (_, open) = a.update_presence(Mode::Quic, PlayerMove::default()).await?;
    a.update_presence(
        Mode::Quic,
        PlayerMove {
            lease: open.lease,
            sequence: 1,
            pose: Some(open.pose),
        },
    )
    .await?;
    a.submit_server_command(Mode::Tcp, OpId(4), "/tp 5 4 5")
        .await?;
    assert_eq!(a.fetch_spawn(Mode::Tcp).await?.feet, [5., 4., 5.]);
    for (seq, cmd) in [
        (5, "/time set noon"),
        (6, "/time add 2"),
        (6, "/time add 2"),
        (7, "/weather rain"),
        (8, "/time stop"),
    ] {
        a.submit_server_command(Mode::Tcp, OpId(seq), cmd).await?;
    }
    auth.tick()?;
    let (_, reply) = a
        .submit_server_command(Mode::Quic, OpId(9), "/time query")
        .await?;
    assert!(reply.message.contains("14.00h (frozen)"));
    assert!(a
        .submit_server_command(Mode::Tcp, OpId(10), "/weather not-registered")
        .await
        .is_err());
    let mut view = WildlifeClient::default();
    b.fetch_wildlife(Mode::Quic, &mut view, &[support::POS])
        .await?;
    let env = view.view().unwrap().env;
    assert_eq!(env.weather(), mw_world::environment::WEATHER_RAIN);
    assert_eq!(
        env.phase_ms(),
        mw_world::environment::DEFAULT_DAY_MS * 14 / 24
    );
    assert_eq!(env.sim_ms(), 50);
    task.abort();
    Ok(())
}
