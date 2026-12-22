//! 远端联机 `mw-sculpt` 集成测试：权限拦截、跨区块广播、状态方块保护、参数上限与撤销重做。

use mw_net::{
    Mode, NetSession, PlayerId, PlayerPose, RemoteConfig, SessionEvent, SessionState, Trust,
};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{
    BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos, Registry,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICKET_BUILDER: [u8; 32] = [41; 32];
const TICKET_VIEWER: [u8; 32] = [42; 32];
const C0: ChunkPos = ChunkPos::new(0, 0, 0);
const C1: ChunkPos = ChunkPos::new(1, 0, 0);

fn create_save(dir: &Path) -> (Arc<dyn BlockRegistry + Send + Sync>, BlockId, BlockId) {
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let chest = blocks
        .register(BlockDef {
            usable: true,
            ..BlockDef::solid("base:chest", 2)
        })
        .unwrap();
    let mut store = DirStore::create(dir, &blocks, WorldMeta::default()).unwrap();
    let mut chunk0 = Chunk::default();
    chunk0.set(LocalPos::new(0, 0, 0), stone);
    chunk0.set(LocalPos::new(15, 2, 2), chest);
    let chunk1 = Chunk::default();
    store.put(C0, &chunk0);
    store.put(C1, &chunk1);
    store.flush().unwrap();
    (Arc::new(blocks), stone, chest)
}

fn wait_for<F>(session: &NetSession, timeout: Duration, mut pred: F)
where
    F: FnMut(&SessionEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        for ev in session.poll_events() {
            if pred(&ev) {
                return;
            }
            seen.push(format!("{ev:?}"));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("timed out waiting for session event; seen={seen:?}");
}

fn wait_for_chunks<F>(
    session: &NetSession,
    latest: &mut BTreeMap<ChunkPos, Chunk>,
    timeout: Duration,
    mut pred: F,
) where
    F: FnMut(&BTreeMap<ChunkPos, Chunk>) -> bool,
{
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        for ev in session.poll_events() {
            if let SessionEvent::ChunkUpdated { pos, chunk, .. } = ev {
                latest.insert(pos, chunk);
            }
        }
        if pred(latest) {
            return;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!(
        "timed out waiting for chunk updates: c0={:?} c1={:?}",
        latest.get(&C0).map(|c| (
            c.get(LocalPos::new(14, 2, 2)),
            c.get(LocalPos::new(15, 2, 2))
        )),
        latest.get(&C1).map(|c| c.get(LocalPos::new(0, 2, 2)))
    );
}

fn send_and_expect(
    session: &NetSession,
    latest: &mut BTreeMap<ChunkPos, Chunk>,
    cmd: &str,
    want_ok: bool,
) -> String {
    session.send_server_command(cmd);
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let mut got = None;
        for ev in session.poll_events() {
            match ev {
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    latest.insert(pos, chunk);
                }
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    assert_eq!(ok, want_ok, "cmd={cmd} msg={message}");
                    got = Some(message);
                }
                _ => {}
            }
        }
        if let Some(msg) = got {
            return msg;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("timed out waiting for command receipt: {cmd}");
}

#[test]
fn remote_sculpt_enforces_perms_protects_stateful_and_syncs_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let save_dir = dir.path().join("save");
    let (blocks, stone, chest) = create_save(&save_dir);
    let id = Identity::load_or_create(&dir.path().join("id")).unwrap();
    let trust = Trust::Pinned(id.fingerprint());

    let mut grants = AuthorityGrants::new();
    for pos in [C0, C1] {
        grants
            .grant(hash_ticket(&TICKET_BUILDER), PlayerId(1), 1, pos)
            .unwrap();
        grants
            .grant(hash_ticket(&TICKET_VIEWER), PlayerId(2), 1, pos)
            .unwrap();
    }
    grants.grant_command(PlayerId(1), CommandPerm::Sculpt);

    let rt = tokio::runtime::Runtime::new().unwrap();
    let (addr, server_task) = rt.block_on(async {
        let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, grants)).unwrap();
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
            .await
            .unwrap()
            .with_authority(auth);
        let addr = server.local_addr();
        let task = tokio::spawn(server.run());
        (addr, task)
    });

    let builder = NetSession::connect(
        RemoteConfig {
            addr,
            trust: trust.clone(),
            ticket: TICKET_BUILDER,
            mode: Mode::Quic,
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
        },
        Arc::clone(&blocks),
    );
    let viewer = NetSession::connect(
        RemoteConfig {
            addr,
            trust,
            ticket: TICKET_VIEWER,
            mode: Mode::Tcp,
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
        },
        blocks,
    );

    for s in [&builder, &viewer] {
        wait_for(s, Duration::from_secs(5), |ev| {
            matches!(
                ev,
                SessionEvent::StateChanged(SessionState::Connected { .. })
            )
        });
        s.set_loaded_chunks(vec![C0, C1]);
        s.chunk_source().try_generate(C0);
        s.chunk_source().try_generate(C1);
        s.set_pose(Some(PlayerPose {
            feet: [0.5, 1.0, 0.5],
            ..Default::default()
        }));
    }

    let mut b_chunks = BTreeMap::new();
    let mut v_chunks = BTreeMap::new();
    wait_for_chunks(&builder, &mut b_chunks, Duration::from_secs(5), |m| {
        m.contains_key(&C0) && m.contains_key(&C1)
    });
    wait_for_chunks(&viewer, &mut v_chunks, Duration::from_secs(5), |m| {
        m.contains_key(&C0) && m.contains_key(&C1)
    });

    // 无权限玩家被拒
    send_and_expect(&viewer, &mut v_chunks, "//set base:stone", false);

    // 极端平滑迭代参数被拒
    send_and_expect(&builder, &mut b_chunks, "//pos1 14 2 2", true);
    send_and_expect(&builder, &mut b_chunks, "//pos2 16 2 2", true);
    send_and_expect(&builder, &mut b_chunks, "//smooth 33", false);
    send_and_expect(&builder, &mut b_chunks, "//smooth 4294967295", false);

    // 跨区块填充，保护 (15,2,2) 处的箱子并同步到所有在线客户端
    let set_msg = send_and_expect(&builder, &mut b_chunks, "//set base:stone", true);
    assert!(set_msg.contains("skipped 1"), "unexpected: {set_msg}");
    let check_stone = |m: &BTreeMap<ChunkPos, Chunk>| {
        m.get(&C0)
            .is_some_and(|c| c.get(LocalPos::new(14, 2, 2)) == stone)
            && m.get(&C0)
                .is_some_and(|c| c.get(LocalPos::new(15, 2, 2)) == chest)
            && m.get(&C1)
                .is_some_and(|c| c.get(LocalPos::new(0, 2, 2)) == stone)
    };
    wait_for_chunks(&builder, &mut b_chunks, Duration::from_secs(5), check_stone);
    wait_for_chunks(&viewer, &mut v_chunks, Duration::from_secs(5), check_stone);

    // 含箱子选区 //cut -> //paste 成功且不破坏箱子
    send_and_expect(&builder, &mut b_chunks, "//cut", true);
    send_and_expect(&builder, &mut b_chunks, "//paste", true);
    wait_for_chunks(&viewer, &mut v_chunks, Duration::from_secs(5), check_stone);

    // //undo 撤销三次（paste + cut + set）回到空地（箱子仍在）
    send_and_expect(&builder, &mut b_chunks, "//undo 3", true);
    let check_undone = |m: &BTreeMap<ChunkPos, Chunk>| {
        m.get(&C0)
            .is_some_and(|c| c.get(LocalPos::new(14, 2, 2)) == BlockId(0))
            && m.get(&C0)
                .is_some_and(|c| c.get(LocalPos::new(15, 2, 2)) == chest)
            && m.get(&C1)
                .is_some_and(|c| c.get(LocalPos::new(0, 2, 2)) == BlockId(0))
    };
    wait_for_chunks(
        &builder,
        &mut b_chunks,
        Duration::from_secs(5),
        check_undone,
    );
    wait_for_chunks(&viewer, &mut v_chunks, Duration::from_secs(5), check_undone);

    // //redo 全部重做
    send_and_expect(&builder, &mut b_chunks, "//redo 3", true);
    wait_for_chunks(&viewer, &mut v_chunks, Duration::from_secs(5), check_stone);

    builder.disconnect();
    viewer.disconnect();
    server_task.abort();
}
