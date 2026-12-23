//! `mw-net` 与 `mw-play` 联合集成测试：验证真实服务端握手、区块同步、
//! 放置/破坏方块、断线重连后 `Outbox::resume()` 幂等重试及在线玩家列表查询。

mod traffic_check;

use glam::Vec3;
use mw_net::{
    CommandFailure, Mode, NetSession, PlayerId, RemoteChunkSource, RemoteConfig, SessionCmd,
    SessionEvent, SessionState, Trust,
};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::identity::Identity;
use mw_network::Server;
use mw_play::{PackConfig, VoxelGame};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICKET: [u8; 32] = [42; 32];
const ORIGIN_CHUNK: ChunkPos = ChunkPos::new(0, 0, 0);

fn create_save(dir: &Path, registry: &Registry) {
    let mut store = DirStore::create(dir, registry, WorldMeta::default()).expect("create save");
    let mut chunk = Chunk::default();
    let stone = registry
        .lookup("base:stone")
        .expect("base:stone registered");
    chunk.set(LocalPos::new(1, 1, 1), stone);
    store.put(ORIGIN_CHUNK, &chunk);
    store.flush().expect("flush save");
}

fn make_grants() -> AuthorityGrants {
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&TICKET), PlayerId(9), 1, ORIGIN_CHUNK)
        .expect("grant");
    // 放置要消耗背包物品，测试经 /give 备料。
    grants.grant_commands(PlayerId(9), [mw_network::authority::CommandPerm::Give]);
    grants
}

fn start_server(
    rt: &tokio::runtime::Runtime,
    save_dir: &Path,
    id: &Identity,
    bind_addr: std::net::SocketAddr,
) -> (
    std::net::SocketAddr,
    Arc<AuthorityService>,
    tokio::task::JoinHandle<()>,
) {
    let auth = AuthorityService::open(AuthorityConfig::new(save_dir, make_grants()))
        .expect("open authority");
    let (addr, handle) = rt.block_on(async {
        let server = Server::bind(bind_addr, Mode::Tcp, id)
            .await
            .expect("bind server")
            .with_authority(auth.clone());
        let addr = server.local_addr();
        let handle = tokio::spawn(async move {
            let _ = server.run().await;
        });
        (addr, handle)
    });
    (addr, auth, handle)
}

fn wait_for<F>(session: &NetSession, timeout: Duration, mut pred: F)
where
    F: FnMut(&SessionEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    let mut seen: Vec<String> = Vec::new();
    while Instant::now() < deadline {
        for ev in session.poll_events() {
            let matched = pred(&ev);
            seen.push(match &ev {
                SessionEvent::Spawn { feet } => format!("Spawn({feet:?})"),
                SessionEvent::HandshakeAccepted { .. } => "HandshakeAccepted".into(),
                SessionEvent::HandshakeRejected { mismatch, .. } => {
                    format!("HandshakeRejected({mismatch})")
                }
                SessionEvent::StateChanged(s) => format!("{s:?}"),
                SessionEvent::ChunkUpdated { pos, .. } => format!("ChunkUpdated({pos:?})"),
                SessionEvent::Presence { players, .. } => format!("Presence({})", players.len()),
                SessionEvent::Wildlife(_) => "Wildlife".into(),
                SessionEvent::ActorDeaths(_) => "ActorDeaths".into(),
                SessionEvent::Village(_) => "Village".into(),
                SessionEvent::Held(list) => format!("Held({})", list.len()),
                SessionEvent::Helm(t) => format!("Helm({})", t.step),
                SessionEvent::Vehicles(f) => format!("Vehicles({})", f.vehicles.len()),
                SessionEvent::Motions(m) => format!("Motions({})", m.len()),
                SessionEvent::PipeCargo(m) => format!("PipeCargo({})", m.cargo.len()),
                SessionEvent::ChunkRevoked { pos } => format!("Revoked({pos:?})"),
                SessionEvent::Roster { players, .. } => format!("Roster({})", players.len()),
                SessionEvent::Inventory { revision, .. } => format!("Inventory({revision})"),
                SessionEvent::Died { seq, .. } => format!("Died({seq})"),
                SessionEvent::Vitals { .. } => "Vitals".to_owned(),
                SessionEvent::ChestContents { pos, revision, .. } => {
                    format!("ChestContents({pos:?}, {revision})")
                }
                SessionEvent::ChestQueryFailed { pos, .. } => format!("ChestQueryFailed({pos:?})"),
                SessionEvent::MachineContents { pos, revision, .. } => {
                    format!("MachineContents({pos:?}, {revision})")
                }
                SessionEvent::MachineQueryFailed { pos, .. } => {
                    format!("MachineQueryFailed({pos:?})")
                }
                SessionEvent::VaultContents { pos, .. } => format!("VaultContents({pos:?})"),
                SessionEvent::VaultQueryFailed { pos, .. } => format!("VaultQueryFailed({pos:?})"),
                SessionEvent::CommandAck { op, .. } => format!("CommandAck({op:?})"),
                SessionEvent::CommandErr { op, error, .. } => {
                    format!("CommandErr({op:?}, {error})")
                }
                SessionEvent::ChatMessage { seq, sender, .. } => {
                    format!("ChatMessage({seq}, {})", sender.0)
                }
                SessionEvent::ChatErr { error } => format!("ChatErr({error})"),
                SessionEvent::ServerCommandResult { op, ok, .. } => {
                    format!("ServerCommandResult({op:?}, {ok})")
                }
                SessionEvent::DeckBlocks { space, .. } => format!("DeckBlocks({space})"),
                SessionEvent::Decks { list, .. } => format!("Decks({})", list.rings.len()),
                SessionEvent::DimensionChanged { scope } => format!("DimensionChanged({scope:?})"),
            });
            if matched {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("timed out waiting for expected session event; seen={seen:?}");
}

#[test]
fn remote_session_sync_place_reconnect_idempotent_and_roster() {
    let home = tempfile::tempdir().expect("tempdir");
    let save_dir = home.path().join("save");
    let (source, req_rx) = RemoteChunkSource::pair();
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        source.clone(),
        Vec3::new(0.5, 4.0, 0.5),
        mw_stream::StreamConfig::default(),
        PackConfig::default(),
    )
    .expect("open_remote");
    let stone_id = game.registry().lookup("base:stone").expect("stone");
    let sand_id = game.registry().lookup("base:sand").expect("sand");
    create_save(&save_dir, game.registry());

    let id = Identity::load_or_create(&home.path().join("id")).expect("identity");
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio rt");
    let (addr, auth, handle) = start_server(&rt, &save_dir, &id, "127.0.0.1:0".parse().unwrap());

    let cfg = RemoteConfig {
        addr,
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode: Mode::Tcp,
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
    };
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, req_rx);
    session.set_loaded_chunks(vec![ORIGIN_CHUNK]);

    let mut saw_connected = false;
    let mut saw_initial = false;
    let mut saw_roster = false;
    // Windows 回环端口关闭时每次 TCP SYN 重试约 2 秒，预留充足超时避免误报。
    wait_for(&session, Duration::from_secs(20), |ev| {
        match ev {
            SessionEvent::StateChanged(SessionState::Connected { .. }) => saw_connected = true,
            SessionEvent::Spawn { feet } => {
                assert_eq!(feet, &[1.5, 2., 1.5]);
                game.apply_remote_spawn(*feet);
                assert!(!game.remote_ready());
            }
            SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == ORIGIN_CHUNK => {
                game.apply_remote_chunk(*pos, chunk.clone());
                saw_initial = true;
            }
            SessionEvent::Roster { players, .. } => {
                saw_roster = players.iter().any(|p| p.id == PlayerId(9));
            }
            _ => {}
        }
        saw_connected && saw_initial && saw_roster
    });
    assert_eq!(game.block(BlockPos::new(1, 1, 1)), Some(stone_id));
    assert!(game.loaded_chunks().contains(&ORIGIN_CHUNK));
    assert!(game.remote_ready());

    // 放置要消耗物品：先经服务端命令发放，等回执后再放。
    session.send_server_command("/give sand 3");
    wait_for(&session, Duration::from_secs(20), |ev| {
        matches!(ev, SessionEvent::ServerCommandResult { ok: true, .. })
    });

    // 放置方块并验证权威回执与本地增量更新。
    session
        .send(SessionCmd::PlaceBlock {
            pos: [2, 2, 2],
            block: "base:sand".to_owned(),
        })
        .unwrap();
    let mut saw_sand = false;
    wait_for(&session, Duration::from_secs(20), |ev| {
        if let SessionEvent::ChunkUpdated { pos, chunk, .. } = ev {
            if *pos == ORIGIN_CHUNK {
                game.apply_remote_chunk(*pos, chunk.clone());
                saw_sand = game.block(BlockPos::new(2, 2, 2)) == Some(sand_id);
            }
        }
        saw_sand
    });
    assert_eq!(auth.placements().expect("placements"), 1);

    // 无效名称得到的是封存后的明确拒绝；编码失败没有操作号。
    for (name, expected) in [
        ("", CommandFailure::NotSent),
        ("base:absent", CommandFailure::NotExecuted),
    ] {
        let key = session
            .send(SessionCmd::PlaceBlock {
                pos: [2, 2, 2],
                block: name.into(),
            })
            .unwrap();
        wait_for(&session, Duration::from_secs(20), |ev| {
            if let SessionEvent::CommandErr {
                prediction,
                op,
                failure,
                ..
            } = ev
            {
                assert_eq!(*prediction, key);
                assert_eq!(*failure, expected);
                assert_eq!(op.is_some(), expected == CommandFailure::NotExecuted);
                return true;
            }
            false
        });
    }
    assert_eq!(auth.placements().unwrap(), 1);

    // 重启后的新实例只核对旧操作，不盲目执行上次会话的请求。
    auth.save_at_boundary(&save_dir).expect("save boundary");
    handle.abort();
    std::thread::sleep(Duration::from_millis(80));
    let old = session
        .send(SessionCmd::BreakBlock { pos: [2, 2, 2] })
        .unwrap();
    wait_for(&session, Duration::from_secs(20), |ev| {
        matches!(
            ev,
            SessionEvent::StateChanged(SessionState::Reconnecting { .. })
        )
    });

    let (_addr2, auth2, handle2) = start_server(&rt, &save_dir, &id, addr);
    wait_for(
        &session,
        Duration::from_secs(20),
        |ev| matches!(ev, SessionEvent::CommandErr { prediction, failure:CommandFailure::Unknown | CommandFailure::NotSent, .. } if *prediction == old),
    );
    assert_eq!(auth2.placements().unwrap(), 1);
    let fresh = session
        .send(SessionCmd::BreakBlock { pos: [2, 2, 2] })
        .unwrap();
    assert_ne!(old, fresh);
    let mut saw_ack = false;
    let mut saw_air = false;
    wait_for(&session, Duration::from_secs(20), |ev| {
        match ev {
            SessionEvent::CommandAck { prediction, .. } if *prediction == fresh => saw_ack = true,
            SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == ORIGIN_CHUNK => {
                game.apply_remote_chunk(*pos, chunk.clone());
                saw_air = game.block(BlockPos::new(2, 2, 2)) == Some(BlockId(0));
            }
            _ => {}
        }
        saw_ack && saw_air
    });
    assert_eq!(auth2.placements().expect("placements after reconnect"), 2);

    traffic_check::verify(&session);

    session.disconnect();
    handle2.abort();
}
