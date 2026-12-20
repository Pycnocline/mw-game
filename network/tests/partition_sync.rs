//! 分区生物同步（`MWA2`）：QUIC 与 TCP 两条路径上的授权、分页、撤权，以及旧 `MWA1` 不再提供全世界数据。
use anyhow::Result;
use mw_network::{
    identity::Identity,
    sync::{
        sync_actors, sync_partition, ActorClient, PartClient, PartOp, PartitionConfig,
        PartitionService,
    },
    trust::Trust,
    Limits, Mode, RequestError, Server,
};
use mw_runtime::NameTable;
use mw_session::PlayerId;
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;
use std::{net::SocketAddr, sync::Arc};

const TICKET: [u8; 32] = [7; 32];
const PLAYER: PlayerId = PlayerId(7);
const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };

fn spawn(chunk: ChunkPos, id: u64) -> PartOp {
    PartOp::Spawn {
        chunk,
        delta: WireActorDelta::Spawned {
            id,
            kind_slot: 0,
            pos_mm: [id as i32, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
    }
}

const KINDS: [&str; 1] = ["base:wanderer"];

fn service() -> Arc<PartitionService> {
    let cfg = PartitionConfig {
        max_chunks: 128,
        ..PartitionConfig::default()
    };
    let names = KINDS.iter().map(|n| n.to_string()).collect();
    let svc = PartitionService::new(cfg, names, |t| (*t == TICKET).then_some((PLAYER, 1)));
    Arc::new(svc.unwrap())
}

fn new_client() -> PartClient {
    PartClient::new(&NameTable::from_names(KINDS.iter().map(|n| n.to_string()).collect()).unwrap())
}

async fn start(
    svc: Arc<PartitionService>,
    limits: Limits,
) -> Result<(SocketAddr, Trust, tempfile::TempDir)> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_limits(limits)?
        .with_partition(svc);
    let addr = server.local_addr();
    tokio::spawn(server.run());
    Ok((addr, trust, home))
}

#[tokio::test]
async fn only_granted_chunks_arrive_on_both_transports_and_revocation_clears() -> Result<()> {
    let svc = service();
    svc.publish(&[spawn(A, 1), spawn(A, 2), spawn(B, 3)]);
    svc.grant(PLAYER, A);
    let (addr, trust, _home) = start(svc.clone(), Limits::default()).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut client = new_client();
        let (_, report) =
            sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &[A, B]).await?;
        assert_eq!(report.no_access, vec![B], "{mode:?}");
        assert_eq!(client.mirror().len(), 2, "{mode:?}: 只有 A 的两个生物");
        let (_, again) =
            sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &[A]).await?;
        assert_eq!(again.current, vec![A], "{mode:?}: 已追平");
    }
    // 撤权后下一次请求得到 NoAccess，客户端清空该区块。
    let mut client = new_client();
    sync_partition(addr, Mode::Quic, trust.clone(), TICKET, &mut client, &[A]).await?;
    assert_eq!(client.mirror().len(), 2);
    svc.revoke(PLAYER, A);
    let (_, report) =
        sync_partition(addr, Mode::Tcp, trust.clone(), TICKET, &mut client, &[A]).await?;
    assert_eq!(report.no_access, vec![A]);
    assert!(client.mirror().is_empty());
    Ok(())
}

#[tokio::test]
async fn wrong_ticket_is_rejected_and_requests_use_the_player_pool() -> Result<()> {
    let svc = service();
    svc.publish(&[spawn(A, 1)]);
    svc.grant(PLAYER, A);
    // 未鉴权池为 0：只有按票据归到玩家池的请求才能通过。
    let limits = Limits {
        unauthenticated: 0,
        ..Limits::default()
    };
    let (addr, trust, _home) = start(svc, limits).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut client = new_client();
        for bad in [[0u8; 32], [8u8; 32]] {
            let r = sync_partition(addr, mode, trust.clone(), bad, &mut client, &[A]).await;
            assert!(r.is_err(), "{mode:?}: 错误票据必须被拒绝");
            assert!(client.mirror().is_empty());
        }
        sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &[A]).await?;
        assert_eq!(client.mirror().len(), 1, "{mode:?}");
    }
    Ok(())
}

#[tokio::test]
async fn legacy_world_wide_request_is_incompatible_unless_explicitly_mounted() -> Result<()> {
    let (addr, trust, _home) = start(service(), Limits::default()).await?;
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut old = ActorClient::new(&names);
        let err = sync_actors(addr, mode, trust.clone(), TICKET, &mut old)
            .await
            .unwrap_err();
        assert_eq!(
            RequestError::of(&err),
            Some(RequestError::Incompatible),
            "{mode:?}: {err:#}"
        );
        assert_eq!(old.revision(), 0);
    }
    Ok(())
}

#[tokio::test]
async fn many_big_chunks_converge_over_both_transports_within_the_reply_budget() -> Result<()> {
    let svc = service();
    let chunks: Vec<ChunkPos> = (0..24).map(|x| ChunkPos { x, y: 0, z: 0 }).collect();
    for (n, ch) in chunks.iter().enumerate() {
        let ops: Vec<PartOp> = (0..4000u64)
            .map(|k| spawn(*ch, n as u64 * 10_000 + k + 1))
            .collect();
        svc.publish(&ops);
        svc.grant(PLAYER, *ch);
    }
    let (addr, trust, _home) = start(svc, Limits::default()).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut client = new_client();
        let mut rounds = 0;
        while client.mirror().len() < 24 * 4000 {
            sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &chunks).await?;
            rounds += 1;
            assert!(rounds < 60, "{mode:?}: 不收敛");
        }
        assert!(
            rounds > 1,
            "{mode:?}: 96000 个实体约 5.4 MB，超过一次 4 MiB 回复"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_full_128_chunk_request_fits_both_transports() -> Result<()> {
    let svc = service();
    let chunks: Vec<ChunkPos> = (0..128).map(|x| ChunkPos { x, y: 0, z: 0 }).collect();
    for ch in &chunks {
        svc.publish(&[spawn(*ch, ch.x as u64 + 1)]);
        svc.grant(PLAYER, *ch);
    }
    let (addr, trust, _home) = start(svc, Limits::default()).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        let mut client = new_client();
        let mut rounds = 0;
        while client.mirror().len() < 128 {
            sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &chunks).await?;
            rounds += 1;
            assert!(rounds < 10, "{mode:?}: 不收敛");
        }
        let too_many: Vec<ChunkPos> = (0..129).map(|x| ChunkPos { x, y: 0, z: 0 }).collect();
        let err = sync_partition(addr, mode, trust.clone(), TICKET, &mut client, &too_many).await;
        assert!(err.is_err(), "{mode:?}: 客户端拒绝超过 128 个区块");
    }
    Ok(())
}

#[tokio::test]
async fn mounting_partition_never_allows_legacy_global_bypass() -> Result<()> {
    use mw_network::sync::{ActorPublication, ActorSyncService};
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let legacy = Arc::new(ActorSyncService::world_wide(
        ActorPublication::new(&names)?,
        |_| Some((PLAYER, 1)),
    ));
    let dir = tempfile::tempdir()?;
    let id = Identity::load_or_create(dir.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_partition(service())
        .with_actors(legacy);
    let addr = server.local_addr();
    tokio::spawn(server.run());
    for mode in [Mode::Tcp, Mode::Quic] {
        let mut c = ActorClient::new(&names);
        let err = sync_actors(addr, mode, Trust::Pinned(id.fingerprint()), TICKET, &mut c)
            .await
            .unwrap_err();
        assert_eq!(RequestError::of(&err), Some(RequestError::Incompatible));
    }
    Ok(())
}

#[test]
fn large_page_setting_still_obeys_the_frame_budget_after_history_loss() -> Result<()> {
    use mw_network::sync::part_encode_request;
    let mut cfg = PartitionConfig {
        page_entities: 0,
        ..Default::default()
    };
    assert!(PartitionService::new(cfg, vec![], |_| None).is_err());
    cfg.history.total_bytes = 0;
    cfg.page_entities = usize::MAX;
    let svc = PartitionService::new(cfg, vec![KINDS[0].into()], |_| Some((PLAYER, 1)))?;
    svc.grant(PLAYER, A);
    let mut c = new_client();
    let pull = |c: &mut PartClient| -> Result<_> {
        let q = c.request(&[A]);
        let req = part_encode_request(&TICKET, q.have_table, &q.items);
        let reply = svc.handle(&TICKET, &req[36..])?;
        // 名称表为空时头部占 8 字节，其余空间只有本区块。
        if q.have_table != 0 {
            assert!(reply.len() <= mw_wire::MAX_FRAME + 8);
        }
        c.apply(&q, &reply)
    };
    assert_eq!(pull(&mut c)?.current, [A]);
    svc.publish(&(1..=20_000).map(|i| spawn(A, i)).collect::<Vec<_>>());
    assert_eq!(pull(&mut c)?.more, [A]);
    assert!(c.mirror().is_empty());
    assert_eq!(pull(&mut c)?.current, [A]);
    assert_eq!(c.mirror().len(), 20_000);
    let stats = svc.stats();
    assert_eq!((stats.reads, stats.fallbacks, stats.snapshots), (1, 1, 2));
    Ok(())
}
