//! 服务端 /dim：换维写交接日志，玩家分片记住所在维度，重连（含崩溃后）回到所在维度。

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
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{add_dim_ground, create_dimension_save, stored_player, DEEP_RECORDS, POS};

const TICKET: [u8; 32] = [57; 32];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(5), 1, POS)?;
    grants.grant_commands(PlayerId(5), [CommandPerm::Dim, CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

async fn dim_of(up: &Up) -> Result<String> {
    Ok(up
        .client
        .fetch_spawn(Mode::Tcp)
        .await?
        .scope
        .dim
        .as_str()
        .to_owned())
}

fn select() -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot: 2,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

#[tokio::test]
async fn dim_switch_survives_crash_and_boundary() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_dimension_save(&dir, &DEEP_RECORDS)?;
    add_dim_ground(&dir, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    // 新玩家入场（出生点进日志），换到深层维度，然后崩溃，没有任何存档边界。
    let up = start(&dir, &id).await?;
    let spawn = up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(spawn.scope.dim.as_str(), "base:overworld");
    up.client
        .submit_command(Mode::Quic, OpId(1), &select())
        .await?;
    // 未挂载或未知的维度：拒绝，状态不变。
    assert!(up
        .client
        .submit_server_command(Mode::Tcp, OpId(1), "/dim nowhere:land")
        .await
        .is_err());
    assert_eq!(dim_of(&up).await?, "base:overworld");
    let first = up
        .client
        .submit_server_command(Mode::Tcp, OpId(2), "/dim expedition:deep")
        .await?;
    assert_eq!(dim_of(&up).await?, "expedition:deep");
    crash(up).await;

    // 崩溃重放：玩家回到深层维度，原号重试得到同一回执；新玩家的出生点没有漂移。
    let up = start(&dir, &id).await?;
    assert_eq!(dim_of(&up).await?, "expedition:deep");
    let again = up
        .client
        .submit_server_command(Mode::Quic, OpId(2), "/dim expedition:deep")
        .await?;
    assert_eq!(format!("{:?}", again.1), format!("{:?}", first.1));
    up.auth.save_at_boundary(&dir)?;
    let shard = stored_player(&dir, &blocks, 5)?;
    assert_eq!(shard.dimension, "expedition:deep");
    assert_eq!(shard.position.map(|v| v as f32), spawn.feet);
    crash(up).await;

    // 边界之后重启：分片里的维度被恢复。
    let up = start(&dir, &id).await?;
    assert_eq!(dim_of(&up).await?, "expedition:deep");
    crash(up).await;

    Ok(())
}
