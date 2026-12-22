//! 客户端近处优先区块队列、冷却过滤与滞后 `SetLoadedChunks` 防误撤权回归测试。

use super::chunks::CooldownKind;
use super::*;
use crate::{Mode, PlayerId, Trust};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, RequestError, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, LocalPos, Registry};

struct LoopbackRig {
    w: Worker,
    rx: mpsc::Receiver<SessionEvent>,
    origin: ChunkPos,
    _home: tempfile::TempDir,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for LoopbackRig {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn loopback_rig() -> LoopbackRig {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    let origin = ChunkPos::new(0, 0, 0);
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    floor.set(LocalPos::new(1, 0, 1), stone);
    store.put(origin, &floor);
    store.flush().unwrap();
    drop(store);

    let ticket = [27; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, origin)
        .unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id)
        .await
        .unwrap()
        .with_authority(auth);
    let cfg = RemoteConfig {
        addr: server.local_addr(),
        mode: Mode::Tcp,
        trust: Trust::Pinned(id.fingerprint()),
        ticket,
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
    };
    let server = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let (events, rx) = mpsc::channel();
    let (source, _req) = RemoteChunkSource::pair();
    let mut w = Worker::new(cfg, Arc::new(blocks), source, events);
    w.try_connect().await;
    assert!(w.connected);
    w.collision.clear();
    let _ = rx.try_iter().collect::<Vec<_>>();
    LoopbackRig {
        w,
        rx,
        origin,
        _home: home,
        server,
    }
}

#[tokio::test]
async fn cooldown_preserves_views_and_clears_rejected_on_move() {
    let mut rig = loopback_rig().await;
    let origin = rig.origin;
    // 先取得真实基线视图。
    rig.w.fetch_chunk(origin, true).await;
    assert!(rig.w.views.contains_key(&origin));

    let unreadable = ChunkPos::new(3, 0, 0);
    let busy = ChunkPos::new(4, 0, 0);

    rig.w
        .record_chunk_cooldown(origin, Some(RequestError::Rejected));
    rig.w
        .record_chunk_cooldown(unreadable, Some(RequestError::TerrainUnreadable));
    rig.w.record_chunk_cooldown(busy, Some(RequestError::Busy));

    // 对冷却中且已有基线视图的区块调用 fetch_chunk，不得抹除 views。
    rig.w.fetch_chunk(origin, true).await;
    assert!(
        rig.w.views.contains_key(&origin),
        "冷却中不得无条件清除 views"
    );

    // 服务端确认玩家跨区块后，仅清除 Rejected 冷却，保留 Unreadable 与 Busy。
    rig.w.update_server_chunk_center([20.0, 0.0, 0.0]);
    assert!(!rig.w.is_cooled_down(origin, Instant::now()));
    assert_eq!(
        rig.w.cooldowns.get(&unreadable).map(|(_, k)| *k),
        Some(CooldownKind::Unreadable)
    );
    assert_eq!(
        rig.w.cooldowns.get(&busy).map(|(_, k)| *k),
        Some(CooldownKind::Busy)
    );
}

#[tokio::test]
async fn stale_set_loaded_chunks_does_not_revoke_inflight_chunk_updated() {
    let mut rig = loopback_rig().await;
    let origin = rig.origin;

    // 初始已加载并持有视图。
    rig.w.fetch_chunk(origin, true).await;
    let first_seq = rig.w.chunk_update_seq;
    assert_eq!(first_seq, 1);
    let _ = rig.rx.try_iter().collect::<Vec<_>>();
    rig.w.handle_msg(WorkerMsg::SetLoadedChunks {
        chunks: vec![origin],
        ack_seq: first_seq,
    });

    // 工作线程再次发出新的 ChunkUpdated（seq = 2），主线程尚未消费。
    let view = rig.w.views.get(&origin).unwrap().clone();
    rig.w.emit_chunk_updated(origin, &view);
    assert_eq!(rig.w.chunk_update_seq, 2);
    let _ = rig.rx.try_iter().collect::<Vec<_>>();

    // 滞后的旧快照（ack_seq = 1，不含 origin）到达：不得误发 ChunkRevoked。
    rig.w.handle_msg(WorkerMsg::SetLoadedChunks {
        chunks: Vec::new(),
        ack_seq: first_seq,
    });
    assert!(
        !rig.rx
            .try_iter()
            .any(|e| matches!(e, SessionEvent::ChunkRevoked { pos: p } if p == origin)),
        "滞后的 SetLoadedChunks 不得撤回在途 ChunkUpdated"
    );
    assert!(rig.w.views.contains_key(&origin));

    // 主线程消费 ChunkUpdated 后（ack_seq = 2）若确实卸载了 origin，则正常撤权清理。
    rig.w.handle_msg(WorkerMsg::SetLoadedChunks {
        chunks: Vec::new(),
        ack_seq: 2,
    });
    assert!(rig
        .rx
        .try_iter()
        .any(|e| matches!(e, SessionEvent::ChunkRevoked { pos: p } if p == origin)));
    assert!(!rig.w.views.contains_key(&origin));
}
