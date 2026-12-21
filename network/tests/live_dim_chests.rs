//! 容器按维度分开：同一坐标在两个维度里是两个不同的箱子，崩溃重放与存档边界之后各自还在。

use anyhow::Result;
use mw_mod_containers::Containers;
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
use support::chests::{held, items, make_save_raw, seeded, CHEST};
use support::{add_dim_ground, give, DEEP_RECORDS, POS};

const A: [u8; 32] = [43; 32];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::Dim]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), A);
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

async fn go(up: &Up, op: u64, dim: &str) -> Result<()> {
    up.client
        .submit_server_command(Mode::Tcp, OpId(op), &format!("/dim {dim}"))
        .await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    Ok(())
}

/// 当前维度里 `CHEST` 处箱内圆石件数；没有容器为 `None`。
async fn cobble(up: &Up, owner: Option<u64>) -> Result<Option<u32>> {
    let (_, snap) = up.client.fetch_container(Mode::Tcp, CHEST).await?;
    Ok(match snap.data {
        None => None,
        Some(bytes) => {
            let (access, contents) =
                mw_mod_containers::Access::window(&bytes).map_err(anyhow::Error::msg)?;
            assert_eq!(
                access.as_ref().map(|a| a.owner()),
                owner,
                "归属必须跟随维度和存档"
            );
            let all = Containers::decode(contents, items()).map_err(|e| anyhow::anyhow!(e))?;
            held(&all, CHEST, "cobble")
        }
    })
}

#[tokio::test]
async fn same_position_holds_a_different_chest_in_each_dimension() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save_raw(&dir, Some(&seeded().encode().unwrap()), &DEEP_RECORDS)?;
    add_dim_ground(&dir, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(cobble(&up, None).await?, Some(8));
    give(&up.client, 1, "chest", 1).await?;
    go(&up, 2, "expedition:deep").await?;
    // 深层维度同一坐标没有箱子；放一个下去，是新的空箱子，不动主维度的那个。
    assert_eq!(cobble(&up, None).await?, None);
    let place = AuthorityCommand::PlaceBlock {
        pos: CHEST,
        block: "base:chest".into(),
    };
    let (_, placed) = up
        .client
        .submit_command(Mode::Quic, OpId(3), &place)
        .await?;
    assert_eq!(cobble(&up, Some(7)).await?, Some(0));
    go(&up, 4, "base:overworld").await?;
    assert_eq!(cobble(&up, None).await?, Some(8));
    go(&up, 5, "expedition:deep").await?;
    crash(up).await;

    // 崩溃重放：深层的箱子还在，原号重试得到原回执。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(cobble(&up, Some(7)).await?, Some(0));
    let (_, again) = up.client.submit_command(Mode::Tcp, OpId(3), &place).await?;
    assert_eq!(again, placed);
    go(&up, 6, "base:overworld").await?;
    assert_eq!(cobble(&up, None).await?, Some(8));
    go(&up, 7, "expedition:deep").await?;
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;

    // 存档边界之后重启：两个维度各自的箱子从各自的命名空间读回。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(cobble(&up, Some(7)).await?, Some(0));
    go(&up, 8, "base:overworld").await?;
    assert_eq!(cobble(&up, None).await?, Some(8));
    up.handle.abort();
    Ok(())
}
