//! 在命令回执淘汰和存档重启前后核对退役下界与原始回执。
use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, CommandReceipt, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server, Shutdown,
};
use mw_session::{LedgerConfig, OpId};
use std::sync::Arc;
use tokio::task::JoinHandle;

mod support;
use support::{create_save, give, make_grants, TICKET};

async fn serve(
    auth: &Arc<AuthorityService>,
    id: &Identity,
) -> Result<(LiveClient, Shutdown, JoinHandle<Result<()>>)> {
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    Ok((client, server.shutdown_handle(), tokio::spawn(server.run())))
}

fn place(x: i32) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: [0, 1, x],
        block: "base:stone".into(),
    }
}

async fn check_retries(client: &LiveClient, original: &CommandReceipt) -> Result<()> {
    for mode in [Mode::Quic, Mode::Tcp] {
        let error = client
            .submit_command(mode, OpId(1), &place(1))
            .await
            .expect_err("被淘汰的操作号不能重放");
        assert_eq!(RequestError::of(&error), Some(RequestError::ResyncRequired));
        let (_, kept) = client.submit_command(mode, OpId(2), &place(2)).await?;
        assert_eq!(&kept, original);
    }
    Ok(())
}

#[tokio::test]
async fn evicted_command_receipt_never_reexecutes_the_command() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut cfg = AuthorityConfig::new(&save_dir, make_grants()?);
    // 28 字节回执加 48 字节开销，只能保留一条。
    cfg.receipts = LedgerConfig {
        per_player: 100,
        total: usize::MAX,
        entry_overhead: 48,
    };
    let auth = AuthorityService::open(cfg)?;
    let (client, stop, task) = serve(&auth, &id).await?;
    give(&client, 1, "stone", 10).await?;
    client
        .submit_command(Mode::Quic, OpId(1), &place(1))
        .await?;
    let (_, original) = client
        .submit_command(Mode::Quic, OpId(2), &place(2))
        .await?;
    assert_eq!(auth.placements()?, 2);
    check_retries(&client, &original).await?;
    assert_eq!(auth.placements()?, 2);
    auth.save_at_boundary(&save_dir)?;
    drop(client);
    stop.trigger();
    task.await??;
    drop(auth);

    // 使用新服务、新连接和放宽后的默认预算，只有存档能提供退役下界。
    let restored = AuthorityService::open(AuthorityConfig::new(&save_dir, make_grants()?))?;
    let (client, stop, task) = serve(&restored, &id).await?;
    assert_eq!(restored.placements()?, 2);
    check_retries(&client, &original).await?;
    assert_eq!(restored.placements()?, 2);
    // 下界不能阻塞新的操作号。
    let (_, next) = client.submit_command(Mode::Tcp, OpId(3), &place(3)).await?;
    assert_eq!(next.placements, 3);
    assert_eq!(restored.placements()?, 3);
    drop(client);
    stop.trigger();
    task.await??;
    Ok(())
}

#[tokio::test]
async fn only_an_exact_terminal_receipt_proves_a_refusal() -> Result<()> {
    use mw_network::authority::CommandOutcome;
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, make_grants()?))?;
    let (client, stop, task) = serve(&auth, &id).await?;
    let bad = AuthorityCommand::PlaceBlock {
        pos: [1, 3, 4],
        block: "base:absent".into(),
    };
    give(&client, 1, "stone", 10).await?;
    let spawn = client.fetch_spawn(Mode::Quic).await?;
    assert_eq!(spawn.feet, [0.5, 1., 0.5]);
    let (_, applied) = client.submit_command(Mode::Tcp, OpId(1), &place(1)).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        assert!(client.submit_command(mode, OpId(2), &bad).await.is_err());
        assert_eq!(
            client.query_command(mode, OpId(2), &bad).await?,
            CommandOutcome::NotExecuted
        );
        assert_eq!(
            client.query_command(mode, OpId(2), &place(1)).await?,
            CommandOutcome::Unknown
        );
        assert_eq!(
            client.query_command(mode, OpId(1), &place(1)).await?,
            CommandOutcome::Applied(applied)
        );
        assert!(client
            .submit_command(mode, OpId(2), &place(3))
            .await
            .is_err());
    }
    assert_eq!(auth.placements()?, 1);
    auth.save_at_boundary(&dir)?;
    drop(client);
    stop.trigger();
    task.await??;
    drop(auth);
    let restored = AuthorityService::open(AuthorityConfig::new(&dir, make_grants()?))?;
    let (client, stop, task) = serve(&restored, &id).await?;
    let fresh = client.fetch_spawn(Mode::Tcp).await?;
    assert_ne!(spawn.instance, fresh.instance);
    assert_eq!(fresh.commands, OpId(2));
    assert_eq!(
        client.query_command(Mode::Quic, OpId(2), &bad).await?,
        CommandOutcome::NotExecuted
    );
    assert_eq!(restored.placements()?, 1);
    drop(client);
    stop.trigger();
    task.await??;
    Ok(())
}
