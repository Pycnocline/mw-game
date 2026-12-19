//! 生物同步请求必须带票据：错误票据被拒绝，在途名额计入玩家池而不是未鉴权池。
use anyhow::Result;
use mw_network::{
    identity::Identity,
    sync::{sync_actors, ActorClient, ActorPublication, ActorSyncService},
    trust::Trust,
    Limits, Mode, Server,
};
use mw_runtime::{ActorDelta, ActorPose, ActorRecord, Handle, NameTable, Residency};
use std::sync::Arc;

const TICKET: [u8; 32] = [7; 32];

/// 内部测试用的全世界生物同步服务：只认 `TICKET`。
fn service() -> Result<(Arc<ActorSyncService>, NameTable)> {
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut publication = ActorPublication::new(&names)?;
    publication.publish_deltas(&[ActorDelta::Spawned(ActorRecord {
        id: 1,
        kind: Handle(0),
        pose: ActorPose {
            pos_mm: [0; 3],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
        residency: Residency::Ephemeral,
        next_turn_ms: 0,
    })])?;
    let service = ActorSyncService::world_wide(publication, |ticket| {
        (*ticket == TICKET).then_some((mw_session::PlayerId(7), 1))
    });
    Ok((Arc::new(service), names))
}

#[tokio::test]
async fn wrong_or_missing_ticket_is_rejected_on_both_transports() -> Result<()> {
    let (service, names) = service()?;
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let (addr, limiter) = (server.local_addr(), server.limiter());
    tokio::spawn(server.with_actors(service).run());
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut client = ActorClient::new(&names);
        for bad in [[0u8; 32], [8u8; 32]] {
            let result = sync_actors(addr, mode, trust.clone(), bad, &mut client).await;
            assert!(result.is_err(), "{mode:?}: 错误票据必须被拒绝");
            assert_eq!(client.revision(), 0, "被拒绝的请求不改变客户端状态");
        }
        sync_actors(addr, mode, trust.clone(), TICKET, &mut client).await?;
        assert_eq!(client.revision(), 1, "{mode:?}: 正确票据正常同步");
    }
    assert_eq!(limiter.requests_in_flight(), 0);
    Ok(())
}

#[tokio::test]
async fn actor_requests_use_the_player_pool_not_the_unauthenticated_one() -> Result<()> {
    let (service, names) = service()?;
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let limits = Limits {
        unauthenticated: 0,
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_limits(limits)?;
    let addr = server.local_addr();
    tokio::spawn(server.with_actors(service).run());
    let mut client = ActorClient::new(&names);
    let trust = Trust::Pinned(id.fingerprint());
    sync_actors(addr, Mode::Tcp, trust, TICKET, &mut client).await?;
    assert_eq!(client.revision(), 1);
    Ok(())
}
