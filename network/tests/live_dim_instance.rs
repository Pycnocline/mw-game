//! 额外维度有自己的模拟实例：在深层维度放置的方块只属于该维度，崩溃重放与存档边界之后仍在，
//! 主维度不受影响。非区域宿主没有生成器，维度里存档没有的区块是空区块。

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
use mw_world::{BlockId, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{add_dim_ground, create_dimension_save, give, DEEP_RECORDS, POS};

const TICKET: [u8; 32] = [58; 32];
const STONE: BlockId = BlockId(1);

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

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

fn place(at: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: at,
        block: "base:stone".into(),
    }
}

/// 读发布场景里 (3,1,0) 的方块；场景属于玩家当前所在维度。
async fn block(up: &Up, blocks: &Registry, op: u64) -> Result<BlockId> {
    let (_, _, view) = up
        .client
        .fetch_scene(Mode::Tcp, OpId(op), POS, None, blocks, None)
        .await?;
    Ok(view.scene().chunk.get(LocalPos::new(3, 1, 0)))
}

async fn go(up: &Up, op: u64, dim: &str) -> Result<()> {
    up.client
        .submit_server_command(Mode::Tcp, OpId(op), &format!("/dim {dim}"))
        .await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    Ok(())
}

#[tokio::test]
async fn extra_dimension_has_its_own_world_that_survives_crash_and_boundary() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_dimension_save(&dir, &DEEP_RECORDS)?;
    add_dim_ground(&dir, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let c = &up.client;
    c.fetch_spawn(Mode::Tcp).await?;
    give(c, 1, "stone", 4).await?;
    c.submit_command(Mode::Quic, OpId(1), &select(3)).await?;
    go(&up, 2, "expedition:deep").await?;
    // 深层维度是独立的世界：主维度的沙在这里不存在，这里放的石头也只在这里。
    assert_eq!(block(&up, &blocks, 900).await?, BlockId(0));
    let (_, placed) = c
        .submit_command(Mode::Quic, OpId(3), &place([3, 1, 0]))
        .await?;
    assert_eq!(block(&up, &blocks, 901).await?, STONE);
    go(&up, 4, "base:overworld").await?;
    assert_eq!(block(&up, &blocks, 902).await?, BlockId(0));
    go(&up, 5, "expedition:deep").await?;
    crash(up).await;

    // 崩溃重放：深层维度里的放置还在，原号重试得到原回执，主维度仍然没有。
    let up = start(&dir, &id).await?;
    assert_eq!(
        up.client.fetch_spawn(Mode::Tcp).await?.scope.dim.as_str(),
        "expedition:deep"
    );
    assert_eq!(block(&up, &blocks, 910).await?, STONE);
    let (_, again) = up
        .client
        .submit_command(Mode::Tcp, OpId(3), &place([3, 1, 0]))
        .await?;
    assert_eq!(again, placed);
    go(&up, 6, "base:overworld").await?;
    assert_eq!(block(&up, &blocks, 911).await?, BlockId(0));
    go(&up, 7, "expedition:deep").await?;
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;

    // 存档边界之后重启：方块从该维度自己的区域文件读回。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(block(&up, &blocks, 920).await?, STONE);
    go(&up, 8, "base:overworld").await?;
    assert_eq!(block(&up, &blocks, 921).await?, BlockId(0));
    up.handle.abort();
    Ok(())
}
