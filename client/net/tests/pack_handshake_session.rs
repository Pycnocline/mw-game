//! 客户端 `NetSession` 进服前玩法包握手集成测试：覆盖 QUIC 与 TCP 双传输、纯底座与拒绝阻断。

use mw_net::{
    Mode, NetSession, PackRequirements, RemoteChunkSource, RemoteConfig, RequiredPack,
    RequirementMismatch, SemVer, SessionCmd, SessionEvent, SessionState, Trust, ENGINE_VERSION,
};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, PackManifest},
    identity::Identity,
    Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_session::PlayerId;
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::time::{Duration, Instant};

const TICKET: [u8; 32] = [11; 32];
const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

const fn manifest(id: &'static str) -> PackManifest {
    PackManifest {
        id,
        version: ENGINE_VERSION,
        engine_min: ENGINE_VERSION,
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

fn create_save(dir: &Path, registry: &Registry) {
    let mut store = DirStore::create(dir.to_path_buf(), registry, WorldMeta::default()).unwrap();
    let mut chunk = Chunk::default();
    chunk.set(
        LocalPos::new(2, 1, 3),
        registry.lookup("base:stone").unwrap(),
    );
    store.put(ORIGIN, &chunk);
    store.flush().unwrap();
}

fn grants() -> AuthorityGrants {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PlayerId(1), 1, ORIGIN)
        .unwrap();
    g
}

fn collect_until(
    session: &NetSession,
    timeout: Duration,
    mut done: impl FnMut(&[SessionEvent]) -> bool,
) -> Vec<SessionEvent> {
    let mut all = Vec::new();
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        all.extend(session.poll_events());
        if done(&all) {
            return all;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("timed out waiting for session event; seen={all:?}");
}

#[test]
fn client_session_accepts_matching_and_rejects_mismatch_before_entering_world() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    for mode in [Mode::Quic, Mode::Tcp] {
        let home = tempfile::tempdir().unwrap();
        let save_dir = home.path().join("save");
        let (source, _rx) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            glam::Vec3::new(0.5, 4.0, 0.5),
            mw_stream::StreamConfig::default(),
            // 服务端的农耕包会往方块表里追加农耕方块，客户端注册表也要有，否则场景同步报 unknown server blocks。
            PackConfig {
                enable_farm: true,
                ..PackConfig::sandbox_only()
            },
        )
        .unwrap();
        create_save(&save_dir, game.registry());

        let mut auth_cfg = AuthorityConfig::new(&save_dir, grants());
        auth_cfg.packs = vec![manifest("farm"), manifest("combat")];
        let auth = AuthorityService::open(auth_cfg).unwrap();
        let server_req = auth.requirements().clone();
        let id = Identity::load_or_create(&home.path().join("id")).unwrap();
        let (addr, handle) = rt.block_on(async {
            let server = Server::bind("127.0.0.1:0".parse().unwrap(), mode, &id)
                .await
                .unwrap()
                .with_authority(auth.clone());
            let addr = server.local_addr();
            let handle = tokio::spawn(server.run());
            (addr, handle)
        });

        // 1) 缺包必须在进服前拒绝：不进入 Connected、不发布在线玩家、不执行命令。
        let bad_cfg = RemoteConfig {
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket: TICKET,
            mode,
            expected_packs: PackRequirements::from_entries(
                ENGINE_VERSION,
                vec![RequiredPack::new("combat", ENGINE_VERSION)],
            ),
            appearance_pack: Some("custom-look".into()),
        };
        let bad_session = NetSession::connect(bad_cfg, game.registry_arc());
        bad_session.send(SessionCmd::PlaceBlock {
            pos: [1, 1, 1],
            block: "base:stone".into(),
        });
        let events = collect_until(&bad_session, Duration::from_secs(10), |evs| {
            evs.iter().any(|e| {
                matches!(
                    e,
                    SessionEvent::StateChanged(SessionState::Disconnected { .. })
                )
            })
        });
        assert!(events.iter().any(|e| matches!(
            e,
            SessionEvent::HandshakeRejected {
                mismatch: RequirementMismatch::MissingPack { id, .. },
                ..
            } if id == "farm"
        )));
        assert!(!events.iter().any(|e| matches!(
            e,
            SessionEvent::StateChanged(SessionState::Connected { .. })
                | SessionEvent::Spawn { .. }
                | SessionEvent::ChunkUpdated { .. }
        )));
        assert!(auth.roster().unwrap().players.is_empty());
        assert_eq!(auth.placements().unwrap(), 0);
        bad_session.disconnect();

        // 2) 清单相符且本地纯外观包不同：正常握手进入并同步区块。
        let ok_cfg = RemoteConfig {
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket: TICKET,
            mode,
            expected_packs: server_req,
            appearance_pack: Some("different-visual-pack".into()),
        };
        let ok_session = NetSession::connect(ok_cfg, game.registry_arc());
        ok_session.set_loaded_chunks(vec![ORIGIN]);
        // 无论首次进入还是显式重连，必须重新协商，之后才能收到出生与碰撞基线。
        for reconnect in [false, true] {
            if reconnect {
                ok_session.reconnect();
            }
            let events = collect_until(&ok_session, Duration::from_secs(10), |evs| {
                evs.iter()
                    .skip_while(|e| !matches!(e, SessionEvent::HandshakeAccepted { .. }))
                    .any(|e| matches!(e, SessionEvent::ChunkUpdated { .. }))
            });
            let mut stages: Vec<_> = events
                .iter()
                .filter_map(|e| match e {
                    SessionEvent::HandshakeAccepted { .. } => Some("accepted"),
                    SessionEvent::Spawn { feet } => {
                        assert_eq!(*feet, [2.5, 2., 3.5]);
                        Some("spawn")
                    }
                    SessionEvent::StateChanged(SessionState::Connected { .. }) => Some("connected"),
                    SessionEvent::ChunkUpdated { pos: ORIGIN, .. } => Some("terrain"),
                    _ => None,
                })
                .collect();
            // 连上之后每次量完延迟会再报一次“已连上”，不算新的阶段。
            // 重连时上一次连接的那份也可能还排在最前面。
            let fresh = stages.iter().position(|s| *s == "accepted").unwrap_or(0);
            stages.drain(..fresh);
            stages.dedup();
            stages.truncate(4);
            assert_eq!(stages, ["accepted", "spawn", "connected", "terrain"]);
        }
        ok_session.disconnect();

        // 3) 多出规则包也必须在进服前拒绝。
        let extra_cfg = RemoteConfig {
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket: TICKET,
            mode,
            expected_packs: PackRequirements::from_entries(
                ENGINE_VERSION,
                vec![
                    RequiredPack::new("combat", ENGINE_VERSION),
                    RequiredPack::new("farm", SemVer::new(0, 2, 0)),
                    RequiredPack::new("husbandry", ENGINE_VERSION),
                ],
            ),
            appearance_pack: None,
        };
        let extra_session = NetSession::connect(extra_cfg, game.registry_arc());
        let events = collect_until(&extra_session, Duration::from_secs(10), |evs| {
            evs.iter().any(|e| {
                matches!(
                    e,
                    SessionEvent::StateChanged(SessionState::Disconnected { .. })
                )
            })
        });
        assert!(events.iter().any(|e| matches!(
            e,
            SessionEvent::HandshakeRejected {
                mismatch: RequirementMismatch::UnexpectedPack { .. },
                ..
            }
        )));
        extra_session.disconnect();

        handle.abort();
    }
}
