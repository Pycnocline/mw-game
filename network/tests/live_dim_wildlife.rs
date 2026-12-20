//! 额外维度有自己的环境：天气各维度独立，随维度模拟推进，存档边界之后各自还在。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
        WildlifeClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::environment::{WEATHER_CLEAR, WEATHER_RAIN};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{add_dim_ground, create_dimension_save, DEEP_RECORDS, POS};

const TICKET: [u8; 32] = [61; 32];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(5), 1, POS)?;
    grants.grant_commands(PlayerId(5), [CommandPerm::Dim, CommandPerm::Weather]);
    // 带上全部内置玩法包：额外维度的世界按同一份装配计划建出，各有一份玩法域状态。
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.packs = mw_pack_host::BUILTINS.to_vec();
    let auth = AuthorityService::open(cfg)?;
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

async fn go(up: &Up, op: u64, dim: &str) -> Result<()> {
    up.client
        .submit_server_command(Mode::Tcp, OpId(op), &format!("/dim {dim}"))
        .await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    Ok(())
}

/// 玩家当前所在维度的天气与环境模拟时钟。
async fn env(up: &Up) -> Result<(String, u64)> {
    let mut view = WildlifeClient::default();
    up.client
        .fetch_wildlife(Mode::Tcp, &mut view, &[POS])
        .await?;
    let e = view.view().unwrap().env;
    Ok((e.weather().to_owned(), e.sim_ms()))
}

#[tokio::test]
async fn each_dimension_has_its_own_weather_and_clock() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_dimension_save(&dir, &DEEP_RECORDS)?;
    add_dim_ground(&dir, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(env(&up).await?.0, WEATHER_CLEAR);
    // 在深层维度改天气：只改那个维度。
    go(&up, 1, "expedition:deep").await?;
    up.client
        .submit_server_command(Mode::Tcp, OpId(2), "/weather base:rain")
        .await?;
    assert_eq!(env(&up).await?.0, WEATHER_RAIN);
    go(&up, 3, "base:overworld").await?;
    assert_eq!(env(&up).await?.0, WEATHER_CLEAR);
    // 每个固定步所有维度一起推进。
    up.auth.tick()?;
    assert_eq!(env(&up).await?.1, 50);
    go(&up, 4, "expedition:deep").await?;
    assert_eq!(env(&up).await?, (WEATHER_RAIN.to_owned(), 50));
    up.auth.save_at_boundary(&dir)?;
    up.handle.abort();
    drop(up);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    // 存档边界之后重启：深层维度的天气从它自己的命名空间读回，主维度不受影响。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(env(&up).await?.0, WEATHER_RAIN);
    go(&up, 5, "base:overworld").await?;
    assert_eq!(env(&up).await?.0, WEATHER_CLEAR);
    up.handle.abort();
    Ok(())
}
