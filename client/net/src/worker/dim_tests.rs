//! 换维后的客户端行为：旧代次的请求被拒后取回作用域，丢弃旧缓存并通知主线程。

use super::*;
use crate::{CommandFailure, Mode, PlayerId, PredictionId, Trust};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::dimension::DimensionId;
use mw_network::{identity::Identity, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, LocalPos, Registry};

#[tokio::test]
async fn stale_epoch_clears_caches_and_the_old_write_is_reported_not_executed() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    let pos = ChunkPos::new(0, 0, 0);
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    floor.set(LocalPos::new(2, 0, 3), stone);
    store.put(pos, &floor);
    store.flush().unwrap();
    drop(store);

    let ticket = [21; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, pos)
        .unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id)
        .await
        .unwrap()
        .with_authority(auth.clone());
    let cfg = RemoteConfig {
        addr: server.local_addr(),
        mode: Mode::Tcp,
        trust: Trust::Pinned(id.fingerprint()),
        ticket,
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
    };
    tokio::spawn(server.run());
    let (events, rx) = mpsc::channel();
    let (source, _requests) = RemoteChunkSource::pair();
    let mut w = Worker::new(cfg, Arc::new(blocks), source, events);
    w.try_connect().await;
    assert!(w.connected);
    w.fetch_chunk(pos).await;
    assert!(w.views.contains_key(&pos));
    let old = w.client.scope();
    rx.try_iter().for_each(drop);

    // 权威端把玩家换到新代次（先去别处再回主维度），本端还不知道。
    let gate = auth.dimensions();
    gate.switch(PlayerId(1), DimensionId::main()).unwrap();
    assert_eq!(w.client.scope(), old);

    // 下一次读到旧代次被拒：工作线程取回新作用域，丢弃旧视图并发出事件。
    w.fetch_chunk(pos).await;
    let events: Vec<_> = rx.try_iter().collect();
    assert!(events.iter().any(|e| matches!(
        e,
        SessionEvent::DimensionChanged { scope } if scope.epoch == old.epoch + 1
    )));
    assert!(events
        .iter()
        .any(|e| matches!(e, SessionEvent::ChunkRevoked { pos: p } if *p == pos)));
    assert!(w.views.is_empty() && w.pending_chunks.is_empty());
    assert_eq!(w.client.scope().epoch, old.epoch + 1);

    // 新代次的读取恢复正常。
    w.fetch_chunk(pos).await;
    assert!(w.views.contains_key(&pos));
    assert!(rx
        .try_iter()
        .any(|e| matches!(e, SessionEvent::ChunkUpdated { .. })));

    // 带旧代次发出的写入：服务端不执行，客户端把它报告为“确认未执行”。
    let cmd = AuthorityCommand::PlaceBlock {
        pos: [1, 2, 3],
        block: "base:stone".into(),
    };
    let (op, _) = w.outbox.submit(cmd.encode().unwrap()).unwrap();
    let key = PredictionId(1.try_into().unwrap());
    w.send_op(writes::Pending {
        prediction: key,
        op,
        cmd,
        scope: old,
        retries: 0,
    })
    .await;
    assert_eq!(auth.placements().unwrap(), 0);
    let failed = rx.try_iter().find_map(|e| match e {
        SessionEvent::CommandErr {
            failure,
            prediction,
            ..
        } => Some((failure, prediction)),
        _ => None,
    });
    assert_eq!(failed, Some((CommandFailure::NotExecuted, key)));
}
