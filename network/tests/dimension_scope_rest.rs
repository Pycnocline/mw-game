//! 位姿（`MWV1`）与分区生物（`MWA2`）带维度作用域：旧代次的请求不生效，迟到的回复被丢弃。
use anyhow::Result;
use mw_network::{
    authority::{
        AuthorityConfig, AuthorityService, LiveClient, PlayerMove, Presence, WildlifeClient,
    },
    dimension::{DimScope, DimensionId},
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::PlayerId;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{create_dimension_save, make_grants, DEEP_RECORDS, POS, TICKET};

const PLAYER: PlayerId = PlayerId(7);
const MODES: [Mode; 2] = [Mode::Quic, Mode::Tcp];

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    client: LiveClient,
}

async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_dimension_save(&save, &DEEP_RECORDS)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::new(&save, make_grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        auth,
        client,
    })
}

fn deep() -> DimensionId {
    DimensionId::parse("expedition:deep").unwrap()
}

/// 入场并提交首个位姿，返回服务端接受的位置。
async fn join(client: &LiveClient) -> Result<(u64, Presence)> {
    let (_, open) = client
        .update_presence(Mode::Quic, PlayerMove::default())
        .await?;
    let (_, first) = client
        .update_presence(
            Mode::Quic,
            PlayerMove {
                lease: open.lease,
                sequence: 1,
                pose: Some(open.pose),
            },
        )
        .await?;
    Ok((open.lease, first))
}

fn step(lease: u64, sequence: u64, from: &Presence, dx: f32) -> PlayerMove {
    let mut pose = from.pose;
    pose.feet[0] += dx;
    PlayerMove {
        lease,
        sequence,
        pose: Some(pose),
    }
}

fn code(err: &anyhow::Error) -> Option<RequestError> {
    RequestError::of(err)
}

#[tokio::test]
async fn stale_epoch_pose_is_not_applied_on_both_transports() -> Result<()> {
    let r = rig().await?;
    let (lease, first) = join(&r.client).await?;
    let before = r.client.fetch_spawn(Mode::Tcp).await?.feet;
    assert_eq!(before, first.pose.feet);

    // 玩家换维再回来，代次变为 2；客户端还拿着代次 0。
    let gate = r.auth.dimensions();
    gate.switch(PLAYER, deep())?;
    gate.switch(PLAYER, DimensionId::main())?;
    for (i, mode) in MODES.into_iter().enumerate() {
        let err = r
            .client
            .update_presence(mode, step(lease, 2 + i as u64, &first, 0.5))
            .await
            .expect_err("旧代次的位姿必须丢弃");
        assert_eq!(code(&err), Some(RequestError::StaleDimension));
    }
    let spawn = r.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(spawn.feet, before, "旧位姿没有改变权威位置");
    assert_eq!(spawn.scope.epoch, 2);

    // 取得权威作用域后，同一租约、同一序号的位姿正常生效。
    let (_, moved) = r
        .client
        .update_presence(Mode::Quic, step(lease, 2, &first, 0.5))
        .await?;
    assert_eq!(moved.pose.feet[0], before[0] + 0.5);
    Ok(())
}

#[tokio::test]
async fn unknown_and_mismatched_scopes_are_rejected_for_pose_and_actors() -> Result<()> {
    let r = rig().await?;
    let (lease, first) = join(&r.client).await?;
    let mut view = WildlifeClient::default();
    for scope in [
        DimScope::new(DimensionId::parse("expedition:nowhere").unwrap(), 0),
        DimScope::new(deep(), 0),
        DimScope::new(DimensionId::main(), 9),
    ] {
        r.client.set_scope(scope);
        for mode in MODES {
            let err = r
                .client
                .update_presence(mode, step(lease, 2, &first, 0.5))
                .await
                .expect_err("作用域不符的位姿拒绝");
            assert_eq!(code(&err), Some(RequestError::Rejected));
            let err = r
                .client
                .fetch_wildlife(mode, &mut view, &[POS])
                .await
                .expect_err("作用域不符的生物读取拒绝");
            assert_eq!(code(&err), Some(RequestError::Rejected));
        }
    }
    r.client.set_scope(DimScope::main());
    assert_eq!(r.client.fetch_spawn(Mode::Tcp).await?.feet, first.pose.feet);
    Ok(())
}

#[tokio::test]
async fn stale_epoch_actor_reads_are_rejected_and_environment_stays_global() -> Result<()> {
    let r = rig().await?;
    let gate = r.auth.dimensions();
    gate.switch(PLAYER, deep())?;
    gate.switch(PLAYER, DimensionId::main())?;
    let mut view = WildlifeClient::default();
    for mode in MODES {
        let err = r
            .client
            .fetch_wildlife(mode, &mut view, &[POS])
            .await
            .expect_err("旧代次的生物读取拒绝");
        assert_eq!(code(&err), Some(RequestError::StaleDimension));
    }
    assert!(view.view().is_none(), "被拒的读取没有留下环境或生物视图");
    r.client.fetch_spawn(Mode::Tcp).await?;
    for mode in MODES {
        r.client.fetch_wildlife(mode, &mut view, &[POS]).await?;
    }
    assert!(view.view().is_some());
    Ok(())
}

#[tokio::test]
async fn late_pose_and_actor_replies_are_dropped_by_the_client() -> Result<()> {
    let r = rig().await?;
    let (lease, first) = join(&r.client).await?;
    let newer = DimScope::new(DimensionId::main(), 1);
    // join 先轮询第一个 future：请求带旧作用域发出，随后客户端才采用新作用域。
    let (late, _) = tokio::join!(
        r.client
            .update_presence(Mode::Quic, step(lease, 2, &first, 0.0)),
        async { r.client.set_scope(newer.clone()) }
    );
    let err = late.expect_err("迟到的可见集合不得进入新维度");
    assert_eq!(code(&err), Some(RequestError::StaleDimension));

    r.client.set_scope(DimScope::main());
    let mut view = WildlifeClient::default();
    let (late, _) = tokio::join!(
        r.client.fetch_wildlife(Mode::Tcp, &mut view, &[POS]),
        async { r.client.set_scope(newer.clone()) }
    );
    let err = late.expect_err("迟到的生物回复必须丢弃");
    assert_eq!(code(&err), Some(RequestError::StaleDimension));
    assert!(view.view().is_none(), "迟到的回复没有被应用到镜像");
    Ok(())
}
