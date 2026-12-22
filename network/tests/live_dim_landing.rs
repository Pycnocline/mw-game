//! 换维与重启落点：回到上次离开处，没去过用维度自己的出生点，崩溃重放与存档之后仍记得。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
        PlayerMove, PlayerPose,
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
use support::{add_dim_ground, create_dimension_save, stored_player, POS};

const TICKET: [u8; 32] = [59; 32];
const RECORDS: [(&str, &str); 4] = [
    ("dimensions", "expedition:deep"),
    ("dim.expedition-deep.generator.version", "1"),
    ("dim.expedition-deep.generator.preset", "standard"),
    ("dim.expedition-deep.spawn", "5 0 5"),
];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(5), 1, POS)?;
    grants.grant_commands(PlayerId(5), [CommandPerm::Dim]);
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

async fn go(up: &Up, op: u64, dim: &str) -> Result<[f32; 3]> {
    up.client
        .submit_server_command(Mode::Tcp, OpId(op), &format!("/dim {dim}"))
        .await?;
    Ok(up.client.fetch_spawn(Mode::Tcp).await?.feet)
}

/// 入场并走一步：之后离开才有可记的位置。返回走之前的入场点。
async fn join_and_step(up: &Up) -> Result<[f32; 3]> {
    let (_, joined) = up
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let moved = PlayerPose {
        feet: [
            joined.pose.feet[0] + 1.0,
            joined.pose.feet[1],
            joined.pose.feet[2],
        ],
        ..joined.pose
    };
    up.client
        .update_presence(
            Mode::Tcp,
            PlayerMove {
                lease: joined.lease,
                sequence: 1,
                pose: Some(moved),
            },
        )
        .await?;
    Ok(joined.pose.feet)
}

#[tokio::test]
async fn landing_uses_remembered_position_then_dimension_spawn() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_dimension_save(&dir, &RECORDS)?;
    // 深层维度的出生点 (5,0,5) 是石头，上面两格空气。
    add_dim_ground(&dir, &blocks, "expedition-deep", (5, 0, 5))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let main_spawn = up.client.fetch_spawn(Mode::Tcp).await?.feet;
    assert_eq!(main_spawn, [0.5, 1.0, 0.5]);
    assert_eq!(join_and_step(&up).await?, main_spawn);
    // 没去过深层维度：落在定义里的出生点（脚下方块 (5,0,5)）。
    assert_eq!(go(&up, 1, "expedition:deep").await?, [5.5, 1.0, 5.5]);
    assert_eq!(join_and_step(&up).await?, [5.5, 1.0, 5.5]);
    // 回主维度：回到刚才离开的位置，不是世界出生点。
    assert_eq!(go(&up, 2, "base:overworld").await?, [1.5, 1.0, 0.5]);
    assert_eq!(join_and_step(&up).await?, [1.5, 1.0, 0.5]);
    // 再去深层维度：回到上次离开处。
    assert_eq!(go(&up, 3, "expedition:deep").await?, [6.5, 1.0, 5.5]);
    crash(up).await;

    // 崩溃重放：所在维度和各维度的离开位置都在；刚重启的玩家回到上次离开处。
    let up = start(&dir, &id).await?;
    assert_eq!(
        up.client.fetch_spawn(Mode::Tcp).await?.feet,
        [6.5, 1.0, 5.5]
    );
    assert_eq!(go(&up, 4, "base:overworld").await?, [2.5, 1.0, 0.5]);
    up.auth.save_at_boundary(&dir)?;
    let shard = stored_player(&dir, &blocks, 5)?;
    assert_eq!(
        shard.at,
        vec![
            ("base:overworld".to_owned(), [2.5, 1.0, 0.5].map(f64::from)),
            ("expedition:deep".to_owned(), [6.5, 1.0, 5.5].map(f64::from)),
        ]
    );
    crash(up).await;
    Ok(())
}

#[tokio::test]
async fn logout_and_save_boundary_keep_the_position_across_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_dimension_save(&dir, &RECORDS)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    // 走一步后下线，随即崩溃：靠日志记住。
    let up = start(&dir, &id).await?;
    // 客户端总是先握手取出生点再入场。
    up.client.fetch_spawn(Mode::Tcp).await?;
    let (_, joined) = up
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    assert_eq!(joined.pose.feet, [0.5, 1.0, 0.5]);
    let step = |lease, sequence, x| PlayerMove {
        lease,
        sequence,
        pose: Some(PlayerPose {
            feet: [x, 1.0, 0.5],
            ..Default::default()
        }),
    };
    up.client
        .update_presence(Mode::Tcp, step(joined.lease, 1, 1.5))
        .await?;
    let bye = PlayerMove {
        lease: joined.lease,
        sequence: 2,
        pose: None,
    };
    up.client.update_presence(Mode::Tcp, bye).await?;
    crash(up).await;

    let up = start(&dir, &id).await?;
    assert_eq!(
        up.client.fetch_spawn(Mode::Tcp).await?.feet,
        [1.5, 1.0, 0.5]
    );
    // 在线时存档：不用下线也记得。
    let (_, joined) = up
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    up.client
        .update_presence(Mode::Tcp, step(joined.lease, 1, 2.5))
        .await?;
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;

    let up = start(&dir, &id).await?;
    assert_eq!(
        up.client.fetch_spawn(Mode::Tcp).await?.feet,
        [2.5, 1.0, 0.5]
    );
    crash(up).await;
    Ok(())
}
