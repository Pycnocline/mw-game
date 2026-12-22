//! 客户端近处优先区块队列、冷却过滤与滞后 `SetLoadedChunks` 防误撤权回归测试。

use super::chunks::{CooldownKind, PendingChunks, MAX_PENDING_CHUNKS};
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

#[test]
fn outer_chunk_flood_never_evicts_or_starves_nearby_chunks() {
    let center = ChunkPos::new(12, 4, -12);
    let mut q = PendingChunks::default();

    // 1. 先入队近处缺块，再涌入 2,000+ 外围不可授权区块（模拟 12×6×12 视距洪峰）。
    let mut nearby = Vec::new();
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let p = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                nearby.push(p);
                q.insert(p, Some(center));
            }
        }
    }
    for dx in -12i32..=12 {
        for dy in -6i32..=6 {
            for dz in -12i32..=12 {
                if dx.abs() <= 8 && dy.abs() <= 4 && dz.abs() <= 8 {
                    continue;
                }
                q.insert(
                    ChunkPos::new(center.x + dx, center.y + dy, center.z + dz),
                    Some(center),
                );
            }
        }
    }
    assert_eq!(q.len(), MAX_PENDING_CHUNKS);
    for &p in &nearby {
        assert!(q.contains(&p), "近处缺块 {p:?} 不得被外围洪峰挤出");
    }
    let mut prev_dist = -1i64;
    for _ in 0..nearby.len() {
        let p = q.pop_nearest(Some(center)).unwrap();
        let d = i64::from(p.x - center.x).pow(2)
            + i64::from(p.y - center.y).pow(2)
            + i64::from(p.z - center.z).pow(2);
        assert!(d <= 3, "应优先弹出近处区块，实际弹出 {p:?} (dist_sq={d})");
        assert!(d >= prev_dist, "弹出顺序须按距离非递减");
        prev_dist = d;
    }

    // 2. 反向场景：外围区块先占满队列，随后近处缺块到达，必须挤掉更远的外围项。
    let mut q2 = PendingChunks::default();
    for i in 0..1000 {
        q2.insert(
            ChunkPos::new(center.x + 10 + (i % 20), center.y, center.z + i / 20),
            Some(center),
        );
    }
    assert_eq!(q2.len(), MAX_PENDING_CHUNKS);
    let immediate = ChunkPos::new(center.x, center.y, center.z);
    assert!(q2.insert(immediate, Some(center)));
    assert_eq!(q2.pop_nearest(Some(center)), Some(immediate));
}

#[tokio::test]
async fn cooldown_filters_budget_preserves_views_and_clears_rejected_on_move() {
    let mut rig = loopback_rig().await;
    let origin = rig.origin;
    // 先取得真实基线视图。
    rig.w.fetch_chunk(origin, true).await;
    assert!(rig.w.views.contains_key(&origin));

    let now = Instant::now();
    let center = ChunkPos::new(0, 0, 0);
    rig.w.chunk_center = Some(center);
    let ready = ChunkPos::new(2, 0, 0);
    let unreadable = ChunkPos::new(3, 0, 0);
    let busy = ChunkPos::new(4, 0, 0);

    rig.w
        .record_chunk_cooldown(origin, Some(RequestError::Rejected));
    rig.w
        .record_chunk_cooldown(unreadable, Some(RequestError::TerrainUnreadable));
    rig.w.record_chunk_cooldown(busy, Some(RequestError::Busy));

    // 冷却中的区块不入队；已在队中的冷却块在弹出时跳过，不消耗名额。
    assert!(!rig.w.enqueue_chunk_request(origin, now));
    rig.w.pending_chunks.insert(origin, Some(center));
    assert!(rig.w.enqueue_chunk_request(ready, now));
    assert_eq!(rig.w.pop_next_pending(now), Some(ready));
    assert_eq!(rig.w.pop_next_pending(now), None);

    // 对冷却中且已有基线视图的区块调用 fetch_chunk，不得抹除 views。
    rig.w.fetch_chunk(origin, true).await;
    assert!(
        rig.w.views.contains_key(&origin),
        "冷却中不得无条件清除 views"
    );

    // 玩家移动到新区块后，仅清除 Rejected 冷却，保留 Unreadable 与 Busy 冷却。
    rig.w.update_chunk_center([20.0, 0.0, 0.0]);
    assert!(!rig.w.is_cooled_down(origin, Instant::now()));
    assert_eq!(
        rig.w.cooldowns.get(&unreadable).map(|(_, k)| *k),
        Some(CooldownKind::Unreadable)
    );
    assert_eq!(
        rig.w.cooldowns.get(&busy).map(|(_, k)| *k),
        Some(CooldownKind::Busy)
    );

    // 服务端确认位姿跨区块同样重置 Rejected 冷却。
    rig.w
        .record_chunk_cooldown(origin, Some(RequestError::Rejected));
    rig.w.update_server_chunk_center([40.0, 0.0, 0.0]);
    assert!(!rig.w.is_cooled_down(origin, Instant::now()));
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

#[tokio::test]
async fn real_loopback_outer_flood_does_not_starve_nearby_chunk() {
    let mut rig = loopback_rig().await;
    let origin = rig.origin;

    let now = Instant::now();
    // 先入队有效近处区块，再灌入 600 个不可授权的外围区块。
    assert!(rig.w.enqueue_chunk_request(origin, now));
    for x in 10..40 {
        for z in 10..30 {
            rig.w.enqueue_chunk_request(ChunkPos::new(x, 0, z), now);
        }
    }
    rig.w.sync_chunks().await;
    assert!(
        rig.rx
            .try_iter()
            .any(|e| matches!(e, SessionEvent::ChunkUpdated { pos, .. } if pos == origin)),
        "外围不可授权区块洪峰下，近处有效区块必须正常拉取并下发"
    );
}
