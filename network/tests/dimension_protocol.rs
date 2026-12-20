//! 联机多维协议：请求带维度与代次，服务端丢弃迟到的旧请求，客户端丢弃迟到的旧回复。
use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, CommandOutcome, LiveClient},
    dimension::{DimScope, DimensionId},
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::{OpId, PlayerId};
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{
    add_dim_ground, create_dimension_save, give, make_grants, DEEP_RECORDS, POS, TICKET,
};

const PLAYER: PlayerId = PlayerId(7);
const MODES: [Mode; 2] = [Mode::Quic, Mode::Tcp];

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    client: LiveClient,
    blocks: mw_world::Registry,
}

async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    let blocks = create_dimension_save(&save, &DEEP_RECORDS)?;
    // 换维要按落点规则入场，深层维度得有可站的地面。
    add_dim_ground(&save, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = AuthorityService::open(AuthorityConfig::new(&save, make_grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    give(&client, 1, "stone", 10).await?;
    Ok(Rig {
        _home: home,
        auth,
        client,
        blocks,
    })
}

fn place(x: i32) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: [0, 1, x],
        block: "base:stone".into(),
    }
}

fn deep() -> DimensionId {
    DimensionId::parse("expedition:deep").unwrap()
}

#[tokio::test]
async fn stale_epoch_write_is_dropped_by_the_server_on_both_transports() -> Result<()> {
    let r = rig().await?;
    let gate = r.auth.dimensions();
    assert_eq!(r.client.scope(), DimScope::main());
    // 玩家离开又回到主维度，代次变为 2；客户端还拿着代次 0。
    gate.switch(PLAYER, deep())?;
    gate.switch(PLAYER, DimensionId::main())?;
    for (i, mode) in MODES.into_iter().enumerate() {
        let err = r
            .client
            .submit_command(mode, OpId(10 + i as u64), &place(1))
            .await
            .expect_err("旧代次的写请求必须丢弃");
        assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));
    }
    assert_eq!(r.auth.placements()?, 0, "旧请求没有写进任何维度");
    for mode in MODES {
        let err = r
            .client
            .fetch_scene(mode, OpId(3), POS, None, &r.blocks, None)
            .await
            .expect_err("旧代次的区块读取同样丢弃");
        assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));
        let err = r
            .client
            .prepare_chunk(mode, POS)
            .await
            .expect_err("加载需求同理");
        assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));
    }

    // 取得权威作用域后，同一客户端的写请求正常生效。
    let spawn = r.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(spawn.scope, DimScope::new(DimensionId::main(), 2));
    assert_eq!(r.client.scope(), spawn.scope);
    let (_, receipt) = r
        .client
        .submit_command(Mode::Quic, OpId(20), &place(2))
        .await?;
    assert_eq!((receipt.chunk, receipt.placements), (POS, 1));
    Ok(())
}

#[tokio::test]
async fn extra_dimension_writes_stay_in_that_dimension() -> Result<()> {
    let r = rig().await?;
    let away = r.auth.dimensions().switch(PLAYER, deep())?;
    assert_eq!(away.epoch, 1);
    let spawn = r.client.fetch_spawn(Mode::Quic).await?;
    assert_eq!(spawn.scope, away);
    for (i, mode) in MODES.into_iter().enumerate() {
        // 深层维度有自己的模拟实例：写入生效，但不计入主维度。
        let (_, receipt) = r
            .client
            .submit_command(mode, OpId(1 + i as u64), &place(1 + i as i32))
            .await?;
        assert_eq!(receipt.placements, 1 + i as u64);
        r.client
            .fetch_scene(mode, OpId(10 + i as u64), POS, None, &r.blocks, None)
            .await?;
        r.client.prepare_chunk(mode, POS).await?;
    }
    assert_eq!(r.auth.placements()?, 0, "主维度没有被写入");

    // 未声明的维度连切换都不行。
    assert!(r
        .auth
        .dimensions()
        .switch(PLAYER, DimensionId::parse("expedition:nowhere").unwrap())
        .is_err());
    // 回到主维度（代次 2），新作用域下一切照常。
    r.auth.dimensions().switch(PLAYER, DimensionId::main())?;
    r.client.fetch_spawn(Mode::Tcp).await?;
    let (_, view) = {
        let (t, _, v) = r
            .client
            .fetch_scene(Mode::Quic, OpId(3), POS, None, &r.blocks, None)
            .await?;
        (t, v)
    };
    assert_eq!(view.scene().pos, POS);
    r.client.prepare_chunk(Mode::Tcp, POS).await?;
    Ok(())
}

#[tokio::test]
async fn late_scene_and_command_replies_are_dropped_by_the_client() -> Result<()> {
    let r = rig().await?;
    let newer = DimScope::new(DimensionId::main(), 1);
    // join 先轮询第一个 future：请求带着旧作用域发出，随后客户端才采用新作用域。
    let (late, _) = tokio::join!(
        r.client
            .fetch_scene(Mode::Quic, OpId(1), POS, None, &r.blocks, None),
        async { r.client.set_scope(newer.clone()) }
    );
    let err = late.expect_err("迟到的区块不得进入新视图");
    assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));

    r.client.set_scope(DimScope::main());
    let command = place(3);
    let (late, _) = tokio::join!(
        r.client.submit_command(Mode::Tcp, OpId(5), &command),
        async { r.client.set_scope(newer.clone()) }
    );
    let err = late.expect_err("迟到的回执必须丢弃");
    assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));
    // 服务端当时仍在代次 0，命令确实执行了；用原作用域核账可以取回结果，新作用域查不到。
    let old = DimScope::main();
    let outcome = r
        .client
        .query_command_in(Mode::Quic, OpId(5), &old, &place(3))
        .await?;
    assert!(matches!(outcome, CommandOutcome::Applied(rc) if rc.placements == 1));
    let other = r
        .client
        .query_command_in(Mode::Tcp, OpId(5), &newer, &place(3))
        .await;
    assert!(other.is_err(), "服务端代次 0，未来代次的查询不成立");
    Ok(())
}

#[tokio::test]
async fn receipt_query_survives_a_switch_and_is_bound_to_its_scope() -> Result<()> {
    let r = rig().await?;
    let old = DimScope::main();
    let (_, receipt) = r
        .client
        .submit_command(Mode::Quic, OpId(7), &place(4))
        .await?;
    let gate = r.auth.dimensions();
    gate.switch(PLAYER, deep())?;
    let back = gate.switch(PLAYER, DimensionId::main())?;
    for mode in MODES {
        let found = r
            .client
            .query_command_in(mode, OpId(7), &old, &place(4))
            .await?;
        assert_eq!(found, CommandOutcome::Applied(receipt));
        // 作用域参与摘要：同一操作号在新代次下是另一个请求，查不到回执。
        let unknown = r
            .client
            .query_command_in(mode, OpId(7), &back, &place(4))
            .await?;
        assert_eq!(unknown, CommandOutcome::Unknown);
    }
    // 旧代次的同号写请求不会重放回执，而是被判迟到。
    let err = r
        .client
        .submit_command_in(Mode::Tcp, OpId(7), &old, &place(4))
        .await
        .expect_err("切维后不得重发旧作用域的写请求");
    assert_eq!(RequestError::of(&err), Some(RequestError::StaleDimension));
    assert_eq!(r.auth.placements()?, 1);
    Ok(())
}
