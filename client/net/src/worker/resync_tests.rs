//! 在真实回环连接中分别耗尽命令和场景回执，检查两类请求的恢复策略。

use super::*;
use crate::{Mode, PlayerId, Trust};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, LocalPos, Registry};

#[tokio::test]
async fn expired_write_reconciles_once_and_never_replays_on_reconnect() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    let pos = ChunkPos::new(0, 0, 0);
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    store.put(pos, &Chunk::default());
    store.flush().unwrap();
    drop(store);

    let ticket = [17; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, pos)
        .unwrap();
    let mut config = AuthorityConfig::new(dir, grants);
    config.receipts.per_player = 0;
    let auth = AuthorityService::open(config).unwrap();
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
    let server_task = tokio::spawn(server.run());
    let (events, rx) = mpsc::channel();
    let (source, _requests) = RemoteChunkSource::pair();
    let mut w = Worker::new(cfg, Arc::new(blocks), source, events);
    w.try_connect().await;
    let cmd = AuthorityCommand::PlaceBlock {
        pos: [1, 2, 3],
        block: "base:stone".into(),
    };

    // 模拟回执丢失。服务端已经执行操作 1，并退役了命令和场景各自的操作 1。
    w.client
        .submit_command(Mode::Tcp, OpId(1), &cmd)
        .await
        .unwrap();
    w.client
        .fetch_scene(Mode::Tcp, OpId(1), pos, None, w.blocks.as_ref(), None)
        .await
        .unwrap();
    w.queued_cmds.push_back(cmd);
    // 已认证会话仍能正常收发，但新建探测连接不会通过。过期结果无须再次探测确认。
    w.cfg.trust = Trust::Inspect;
    w.flush_queued_cmds().await;
    assert!(w.connected);
    w.cfg.trust = Trust::Pinned(id.fingerprint());
    assert!(w.outbox.resume().is_empty());
    assert_eq!(w.outbox.ack_upto(), OpId(1), "不得为过期写请求换号");
    assert!(w.queued_cmds.is_empty());
    assert_eq!(w.scene_op, 2, "过期的场景请求必须换号重取");
    let mut checked = false;
    let mut uncertain = false;
    for event in rx.try_iter() {
        match event {
            SessionEvent::ChunkUpdated { chunk, .. } => {
                checked = chunk.get(LocalPos::new(1, 2, 3)) == stone;
            }
            SessionEvent::CommandErr { op, error } => {
                assert_eq!(op, OpId(1));
                assert!(checked && error.contains("outcome unknown"));
                assert!(error.contains("target currently matches"));
                uncertain = true;
            }
            SessionEvent::CommandAck { .. } => panic!("不能凭当前状态推断命令已确认"),
            _ => {}
        }
    }
    assert!(uncertain);
    w.handle_msg(WorkerMsg::Reconnect);
    w.try_connect().await;
    assert!(w.connected);
    assert_eq!(auth.placements().unwrap(), 1);
    assert!(!rx.try_iter().any(|e| matches!(
        e,
        SessionEvent::CommandErr { .. } | SessionEvent::CommandAck { .. }
    )));

    // 本地基线仍与服务端相符。过期后也必须放弃它并收到全量更新。
    w.client
        .fetch_scene(Mode::Tcp, OpId(3), pos, None, w.blocks.as_ref(), None)
        .await
        .unwrap();
    w.fetch_chunk(pos).await;
    assert_eq!(w.scene_op, 4);
    assert!(rx
        .try_iter()
        .any(|e| matches!(e, SessionEvent::ChunkUpdated { .. })));

    // 另一次写入在重连时才发现回执已过期。核对请求 5 和重试 6 都已退役，
    // 不能无限换号、沿用旧基线，也不能把写入留给下次重连。
    let next = AuthorityCommand::PlaceBlock {
        pos: [2, 2, 3],
        block: "base:stone".into(),
    };
    let (op, _) = w.outbox.submit(next.encode().unwrap()).unwrap();
    assert_eq!(op, OpId(2));
    w.client.submit_command(Mode::Tcp, op, &next).await.unwrap();
    w.client
        .fetch_scene(Mode::Tcp, OpId(6), pos, None, w.blocks.as_ref(), None)
        .await
        .unwrap();
    w.handle_msg(WorkerMsg::Reconnect);
    w.try_connect().await;
    assert_eq!(w.scene_op, 6);
    assert!(!w.views.contains_key(&pos));
    assert!(w.cooldowns.contains_key(&pos));
    assert!(w.outbox.resume().is_empty());
    assert_eq!(w.outbox.ack_upto(), op);
    assert_eq!(auth.placements().unwrap(), 2);
    let mut reported = false;
    for event in rx.try_iter() {
        match event {
            SessionEvent::CommandErr { op: id, error } => {
                assert_eq!(id, op);
                assert!(error.contains("outcome unknown"));
                assert!(error.contains("state unavailable"));
                reported = true;
            }
            SessionEvent::CommandAck { .. } | SessionEvent::ChunkUpdated { .. } => {
                panic!("核对失败时不得确认写入或沿用旧区块")
            }
            _ => {}
        }
    }
    assert!(reported);
    server_task.abort();
}
