//! 在真实加密回环上通过 NetSession 验证生物视野，覆盖两种传输及未启用服务的旧宿主。

use mw_net::{
    ActorNameTable, ActorSnapshot, ActorStatus, Mode, NetSession, PlayerId, RemoteConfig,
    SessionCmd, SessionEvent, SessionState, Trust,
};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::identity::Identity;
use mw_network::sync::{PartOp, PartitionConfig, PartitionService, WireActorDelta};
use mw_network::Server;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{sleep, timeout};

const TICKET: [u8; 32] = [72; 32];
const PLAYER: PlayerId = PlayerId(12);
const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

fn service(max_chunks: usize) -> (Arc<PartitionService>, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let queries = count.clone();
    let cfg = PartitionConfig {
        max_chunks,
        ..Default::default()
    };
    let kinds = (0..18).map(|i| format!("base:actor_{i}")).collect();
    let server = PartitionService::new(cfg, kinds, move |ticket| {
        queries.fetch_add(1, Ordering::Relaxed);
        (ticket == &TICKET).then_some((PLAYER, 1))
    })
    .unwrap();
    (Arc::new(server), count)
}

fn local_kinds() -> ActorNameTable {
    ActorNameTable::from_names(vec!["base:actor_3".into(), "base:actor_17".into()]).unwrap()
}

fn spawn(chunk: ChunkPos, id: u64) -> PartOp {
    spawn_kind(chunk, id, 17)
}

fn spawn_kind(chunk: ChunkPos, id: u64, kind_slot: u32) -> PartOp {
    PartOp::Spawn {
        chunk,
        delta: WireActorDelta::Spawned {
            id,
            kind_slot,
            pos_mm: [chunk.x * 16000, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
    }
}

fn connect(server: &Server, id: &Identity, mode: Mode, blocks: Registry) -> NetSession {
    let cfg = RemoteConfig {
        addr: server.local_addr(),
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode,
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
    };
    NetSession::connect(cfg, Arc::new(blocks))
}

/// 进服握手由权威服务应答，分区服务需与其挂在同一宿主上。
fn authority(home: &std::path::Path, blocks: &Registry) -> Arc<AuthorityService> {
    let dir = home.join("save");
    let mut store = DirStore::create(&dir, blocks, WorldMeta::default()).unwrap();
    store.put(ORIGIN, &Chunk::default());
    store.flush().unwrap();
    drop(store);
    let mut grants = AuthorityGrants::new();
    let ticket = hash_ticket(&TICKET);
    grants.grant(ticket, PLAYER, 1, ORIGIN).unwrap();
    AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap()
}

async fn until(mut ready: impl FnMut() -> bool) {
    timeout(Duration::from_secs(12), async {
        while !ready() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("联机状态没有及时收敛");
}

async fn snapshot(session: &NetSession, ready: impl Fn(&ActorSnapshot) -> bool) {
    until(|| {
        session.poll_actors().is_some_and(|s| {
            assert_eq!(s.error, None);
            ready(&s)
        })
    })
    .await;
}

async fn exercise(mode: Mode) {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let limit = if matches!(mode, Mode::Tcp) { 7 } else { 64 };
    let (service, queries) = service(limit);
    let chunks: Vec<_> = (0..65).map(|x| ChunkPos::new(x, 0, 0)).collect();
    for &pos in &chunks {
        service.grant(PLAYER, pos);
    }
    let last = chunks[64];
    let mut ops: Vec<_> = chunks.iter().map(|&p| spawn(p, p.x as u64 + 1)).collect();
    // 本地 0 号句柄属于另一种生物。远端 0 号缺失时，不能误用本地 0 号。
    ops.push(spawn_kind(ORIGIN, 100, 0));
    service.publish(&ops).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), mode, &id)
        .await
        .unwrap()
        .with_authority(authority(home.path(), &Registry::new()))
        .with_partition(service.clone());
    let session = connect(&server, &id, mode, Registry::new());
    let task = tokio::spawn(server.run());
    until(|| {
        session.poll_events().iter().any(|ev| {
            matches!(
                ev,
                SessionEvent::StateChanged(SessionState::Connected { .. })
            )
        })
    })
    .await;
    assert!(session.poll_actors().is_none());
    assert_eq!(queries.load(Ordering::Relaxed), 0);
    for invalid in [0, 65] {
        assert!(session
            .enable_actor_sync(invalid, local_kinds(), vec![ORIGIN])
            .is_err());
    }

    session
        .enable_actor_sync(limit, local_kinds(), [chunks.clone(), chunks].concat())
        .unwrap();
    snapshot(&session, |s| {
        s.chunks.len() == 65 && s.chunks.values().all(|v| *v == ActorStatus::Complete)
    })
    .await;

    let visible = session.poll_actors().unwrap();
    assert_eq!(visible.actors.len(), 65);
    assert!(visible
        .actors
        .iter()
        .all(|(id, a)| *id != 100 && a.kind_slot == 1));

    // 客户端离开不需要等待服务端撤权。重新加入须能用同一授权取回快照。
    session.set_actor_chunks(vec![last, last]);
    snapshot(&session, |s| {
        s.chunks.len() == 1 && s.actors.len() == 1 && s.actors[0].0 == 65
    })
    .await;
    session.set_actor_chunks(vec![ORIGIN, last]);
    snapshot(&session, |s| s.actors.len() == 2).await;
    assert!(service.revoke(PLAYER, last));
    snapshot(&session, |s| {
        s.chunks.get(&last) == Some(&ActorStatus::NoAccess)
            && s.actors.len() == 1
            && s.actors[0].0 == 1
    })
    .await;
    service.grant(PLAYER, last);
    snapshot(&session, |s| s.actors.len() == 2).await;

    // 保留兴趣，丢掉两区块的旧镜像和分页，重新取全量。
    let before = session.poll_actors().unwrap();
    session.reconnect();
    snapshot(&session, |s| {
        !std::ptr::eq(s, before.as_ref())
            && s.actors.len() == 2
            && s.actors.iter().all(|(_, a)| a.kind_slot == 1)
    })
    .await;
    session.set_actor_chunks(Vec::new());
    snapshot(&session, |s| s.chunks.is_empty() && s.actors.is_empty()).await;
    session.disable_actor_sync();
    until(|| session.poll_actors().is_none()).await;
    session.disconnect();
    task.abort();
}

#[tokio::test]
async fn actor_interest_and_reconnect_over_quic() {
    exercise(Mode::Quic).await;
}

#[tokio::test]
async fn actor_interest_and_reconnect_over_tcp() {
    exercise(Mode::Tcp).await;
}

#[tokio::test]
async fn unsupported_actor_requests_leave_authority_commands_working() {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id)
        .await
        .unwrap()
        .with_authority(authority(home.path(), &blocks));
    let session = connect(&server, &id, Mode::Tcp, blocks);
    let task = tokio::spawn(server.run());
    session
        .enable_actor_sync(1, local_kinds(), vec![ORIGIN])
        .unwrap();
    until(|| session.poll_actors().is_some_and(|s| s.error.is_some())).await;
    session.send(SessionCmd::PlaceBlock {
        pos: [1, 2, 3],
        block: "base:stone".into(),
    });
    until(|| {
        session.poll_events().iter().any(|ev| match ev {
            SessionEvent::CommandAck { .. } => true,
            SessionEvent::CommandErr { .. }
            | SessionEvent::StateChanged(SessionState::Reconnecting { .. }) => {
                panic!("生物同步失败不应影响普通命令 {ev:?}")
            }
            _ => false,
        })
    })
    .await;
    session.disconnect();
    task.abort();
}

#[tokio::test]
async fn large_snapshot_is_installed_only_after_the_last_page() {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let (service, queries) = service(1);
    service.grant(PLAYER, ORIGIN);
    // 超过服务端默认的单页上限，需要多次续传。
    let ops: Vec<_> = (1..=20_000).map(|id| spawn(ORIGIN, id)).collect();
    service.publish(&ops).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id)
        .await
        .unwrap()
        .with_authority(authority(home.path(), &Registry::new()))
        .with_partition(service.clone());
    let session = connect(&server, &id, Mode::Tcp, Registry::new());
    let task = tokio::spawn(server.run());
    session
        .enable_actor_sync(1, local_kinds(), vec![ORIGIN])
        .unwrap();
    snapshot(&session, |s| {
        if s.chunks.get(&ORIGIN) != Some(&ActorStatus::Complete) {
            assert!(s.actors.is_empty());
            return false;
        }
        assert_eq!(s.actors.len(), ops.len());
        true
    })
    .await;
    assert!(queries.load(Ordering::Relaxed) >= 2);
    session.disconnect();
    task.abort();
}

#[test]
fn delayed_snapshot_cannot_restore_revoked_actors_even_after_local_leave() {
    use mw_network::sync::{part_encode_request, PartClient, PartRequest};

    let (service, _) = service(1);
    let query = |req: &PartRequest| {
        let wire = part_encode_request(&TICKET, req.have_table, &req.items);
        service.handle(&TICKET, &wire[36..]).unwrap()
    };
    service.grant(PLAYER, ORIGIN);
    service.publish(&[spawn(ORIGIN, 1)]).unwrap();
    let mut client = PartClient::new(&local_kinds());
    let first = client.request(&[ORIGIN]);
    let delayed = query(&first);
    client.apply(&first, &delayed).unwrap();
    assert_eq!(client.mirror().len(), 1);

    assert!(service.revoke(PLAYER, ORIGIN));
    let next = client.request(&[ORIGIN]);
    let revoked = client.apply(&next, &query(&next)).unwrap();
    assert_eq!(revoked.no_access, [ORIGIN]);
    assert!(client.mirror().is_empty());
    client.leave(ORIGIN);
    client.apply(&first, &delayed).unwrap();
    assert!(client.mirror().is_empty());

    service.grant(PLAYER, ORIGIN);
    let fresh = client.request(&[ORIGIN]);
    client.apply(&fresh, &query(&fresh)).unwrap();
    assert_eq!(client.mirror().len(), 1);
}
