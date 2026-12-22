//! 在真实回环连接中分别耗尽命令和场景回执，检查两类请求的恢复策略。

use super::*;
use crate::OpId;
use crate::{CommandFailure, Mode, PlayerId, PredictionId, Trust};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, LocalPos, Registry};
use std::sync::atomic::Ordering;

#[tokio::test]
async fn expired_write_reconciles_once_and_never_replays_on_reconnect() {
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

    let ticket = [17; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, pos)
        .unwrap();
    // 放置要消耗背包里的物品，测试先经 /give 备料。
    grants.grant_commands(PlayerId(1), [mw_network::authority::CommandPerm::Give]);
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
    w.client
        .submit_server_command(Mode::Tcp, OpId(900), "/give stone 4")
        .await
        .unwrap();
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
    let key = PredictionId(1.try_into().unwrap());
    w.queued_cmds.push_back((key, cmd));
    // 已认证会话仍能正常收发，但新建探测连接不会通过。过期结果无须再次探测确认。
    w.cfg.trust = Trust::Inspect;
    w.flush_queued_cmds().await;
    assert!(w.connected);
    w.cfg.trust = Trust::Pinned(id.fingerprint());
    assert!(w.outbox.resume().is_empty());
    assert_eq!(w.outbox.ack_upto(), OpId(1), "不得为过期写请求换号");
    assert!(w.queued_cmds.is_empty());
    assert_eq!(
        w.scene_op.load(Ordering::Relaxed),
        2,
        "过期的场景请求必须换号重取"
    );
    let mut checked = false;
    let mut uncertain = false;
    for event in rx.try_iter() {
        match event {
            SessionEvent::ChunkUpdated { chunk, .. } => {
                checked = chunk.get(LocalPos::new(1, 2, 3)) == stone;
            }
            SessionEvent::CommandErr {
                op,
                failure,
                prediction,
                ..
            } => {
                assert_eq!(op, Some(OpId(1)));
                assert_eq!(prediction, key);
                assert_eq!(failure, CommandFailure::Unknown);
                uncertain = true;
            }
            SessionEvent::CommandAck { .. } => panic!("不能凭当前状态推断命令已确认"),
            _ => {}
        }
    }
    assert!(uncertain && checked);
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
    w.fetch_chunk(pos, false).await;
    assert_eq!(w.scene_op.load(Ordering::Relaxed), 4);
    assert!(rx
        .try_iter()
        .any(|e| matches!(e, SessionEvent::ChunkUpdated { .. })));

    // 重连发现回执退役。服务端通报场景上界，核对需从 7 取全量，写入不能留给下次重连。
    let next = AuthorityCommand::PlaceBlock {
        pos: [2, 2, 3],
        block: "base:stone".into(),
    };
    let (op, _) = w.outbox.submit(next.encode().unwrap()).unwrap();
    assert_eq!(op, OpId(2));
    w.client.submit_command(Mode::Tcp, op, &next).await.unwrap();
    w.in_flight = Some(writes::Pending {
        scope: w.client.scope(),
        prediction: PredictionId(2.try_into().unwrap()),
        op,
        cmd: next,
        retries: 0,
    });
    w.client
        .fetch_scene(Mode::Tcp, OpId(6), pos, None, w.blocks.as_ref(), None)
        .await
        .unwrap();
    w.handle_msg(WorkerMsg::Reconnect);
    w.try_connect().await;
    assert_eq!(w.scene_op.load(Ordering::Relaxed), 7);
    assert!(w.views.contains_key(&pos));
    assert!(w.outbox.resume().is_empty());
    assert_eq!(w.outbox.ack_upto(), op);
    assert_eq!(auth.placements().unwrap(), 2);
    let mut reported = false;
    for event in rx.try_iter() {
        match event {
            SessionEvent::CommandErr {
                op: id, failure, ..
            } => {
                assert_eq!(id, Some(op));
                assert_eq!(failure, CommandFailure::Unknown);
                reported = true;
            }
            SessionEvent::CommandAck { .. } => panic!("核对时不得凭方块状态确认写入"),
            SessionEvent::ChunkUpdated { chunk, .. } => {
                assert_eq!(chunk.get(LocalPos::new(2, 2, 3)), stone)
            }
            _ => {}
        }
    }
    assert!(reported);
    server_task.abort();
}
